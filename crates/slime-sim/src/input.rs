//! The input as data: the values of a game's named actions, each change at its place in the step
//! that it falls in
//! (`docs/adr/0364-the-world-changes-in-its-steps-and-by-commands-between-two-of-them.md`).

use std::collections::VecDeque;
use std::fmt;
use std::time::Duration;

use crate::time::scaled;

/// From which value on an action reads as held: a button is 0 or 1, a trigger anything between.
const HELD: f32 = 0.5;

/// The most changes that wait for a frame ([`InputQueue`]): far more than a person's hands make
/// between two frames. Past it, a change takes the place of its action's last one.
const MAX_CHANGES: usize = 4096;

/// What a player can do in a game, by the name that the game gives it: `walk`, `rest`, `look`. It
/// has a value at every moment, a number whose meaning is the game's: a button's is 0, or 1 while
/// it is held, an axis's from -1 to 1, a look's an angle in radians. The rules read actions, never
/// keys: which key makes which value is the program's to say (`slime_app::Controls`).
///
/// ```
/// use slime_sim::Action;
///
/// const REST: Action = Action::new("rest");
/// assert_eq!(REST.name(), "rest");
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Action(&'static str);

impl Action {
    /// The action named `name`: two of one name are the same action.
    pub const fn new(name: &'static str) -> Self {
        Self(name)
    }

    /// Its name.
    pub const fn name(self) -> &'static str {
        self.0
    }
}

impl fmt::Display for Action {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

/// An action's value from a moment on: it stands, or turns at a rate.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Standing {
    action: Action,
    /// Its value at `since`.
    value: f64,
    /// What a second of real time adds to it.
    rate: f32,
    /// The run's real time from which it holds.
    since: Duration,
}

impl Standing {
    /// An action that nothing gave a value yet.
    fn new(action: Action) -> Self {
        Self {
            action,
            value: 0.0,
            rate: 0.0,
            since: Duration::ZERO,
        }
    }

    /// Its value at `time`, worked out from the moment since which it holds and never from frame to
    /// frame, so that it is the same whatever the frames.
    fn at(&self, time: Duration) -> f64 {
        if self.rate == 0.0 {
            return self.value;
        }
        let seconds = time.saturating_sub(self.since).as_secs_f64();
        self.value + f64::from(self.rate) * seconds
    }

    /// What it becomes when `to` happens to it at `time`.
    fn changed(&self, to: To, time: Duration) -> Self {
        let (value, rate) = match to {
            To::Value(value) => (f64::from(value), self.rate),
            To::Rate(rate) => (self.at(time), rate),
        };
        Self {
            value,
            rate,
            since: time,
            ..*self
        }
    }
}

/// The standing of `action` among `all`, if it has a value.
fn of(all: &[Standing], action: Action) -> Option<&Standing> {
    all.iter().find(|standing| standing.action == action)
}

/// Puts `new` in place of its action's standing among `all`.
fn put(all: &mut Vec<Standing>, new: Standing) {
    match all.iter_mut().find(|old| old.action == new.action) {
        Some(old) => *old = new,
        None => all.push(new),
    }
}

/// What a change gives an action: a value, or the rate at which it turns.
#[derive(Clone, Copy, Debug, PartialEq)]
enum To {
    Value(f32),
    Rate(f32),
}

/// A change that a driver gave, not yet placed.
#[derive(Clone, Copy, Debug)]
struct Arrived {
    action: Action,
    to: To,
    /// How long after the last frame it came.
    after: Duration,
}

/// A change with its place, whose step has not run.
#[derive(Clone, Copy, Debug)]
struct Placed {
    step: u64,
    place: f32,
    standing: Standing,
}

/// How a frame's real time becomes game time, by which its changes are placed in steps.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Span {
    /// The step that game time stands in as the frame begins, and how far in it.
    pub(crate) step: u64,
    pub(crate) into: Duration,
    /// The length of a step.
    pub(crate) length: Duration,
    /// The speed of game time; none while it stands still.
    pub(crate) speed: Option<f64>,
}

impl Span {
    /// The step, and the place in it, of what happens `after` the frame's start.
    fn place(&self, after: Duration) -> (u64, f32) {
        let game = match self.speed {
            Some(speed) => scaled(after, speed),
            None => Duration::ZERO,
        };
        let at = (self.into + game).as_nanos();
        let length = self.length.as_nanos();
        let steps = u64::try_from(at / length).unwrap_or(u64::MAX);
        let place = (at % length) as f64 / length as f64;
        (self.step.saturating_add(steps), place as f32)
    }

    /// How long after the frame's start its step `index`, counted from 0, ends, in real time; the
    /// end of the frame, `whole`, for a step that game time did not bring.
    pub(crate) fn step_end(&self, index: u32, whole: Duration) -> Duration {
        let Some(speed) = self.speed else {
            return whole;
        };
        let game = (self.length * (index + 1)).saturating_sub(self.into);
        scaled(game, speed.recip()).min(whole)
    }
}

/// Where what drives a run puts the values of the game's actions, and where the run keeps them until
/// the step that reads them: `slime-app` puts there what its table makes of the keys, a test or a
/// server its script ([`Host::input_mut`](crate::Host::input_mut)).
///
/// A change is given with when it came, from which the host works out the step whose span of game
/// time holds it, and its place there. So the same changes at the same times give the same steps
/// the same input, however many frames ran meanwhile. One that comes while game time stands still,
/// paused, held or its late steps dropped, belongs to the next step to run, at the place where game
/// time stands; of several of one action there, the first and the last are kept.
///
/// ```
/// use slime_sim::{Action, Host, HostConfig, Simulation, StepContext};
/// use slime_world::World;
///
/// const JUMP: Action = Action::new("jump");
///
/// #[derive(Default)]
/// struct Jumper {
///     jumps: Vec<(u64, f32)>,
/// }
///
/// impl Simulation for Jumper {
///     fn fixed_step(&mut self, ctx: &mut StepContext<'_>, _world: &mut World) {
///         if let Some(place) = ctx.input().pressed_at(JUMP) {
///             self.jumps.push((ctx.steps(), place));
///         }
///     }
/// }
///
/// let config = HostConfig::default();
/// let (mut host, mut game) = (Host::new(&config), Jumper::default());
/// // Two steps and a half after the start, in a frame that holds four of them.
/// host.input_mut().set_after(JUMP, 1.0, config.fixed_step * 5 / 2);
/// host.frame(&mut game, config.fixed_step * 4);
/// assert_eq!(game.jumps.len(), 1);
/// let (step, place) = game.jumps[0];
/// assert_eq!(step, 2);
/// assert!((place - 0.5).abs() < 1e-6);
/// ```
#[derive(Debug, Default)]
pub struct InputQueue {
    /// The run's real time as its last frame ended.
    reached: Duration,
    /// Where game time stands then: its step, and the place in it.
    position: (u64, f32),
    /// The changes given since, in their order.
    arrived: Vec<Arrived>,
    /// How many of them took the place of another, the queue being full.
    past_the_bound: u64,
    /// The changes whose step has not run, in their order.
    waiting: VecDeque<Placed>,
    /// Every action's value once all the changes placed are made.
    latest: Vec<Standing>,
    /// Every action's value as the last step left it.
    stepped: Vec<Standing>,
    /// The real time at which the last step ended.
    step_ended: Duration,
    /// Whether the driver said that the input of the next steps did not come.
    missing: bool,
    /// What the last frame reads, and the last step.
    frame: Input,
    step: Input,
}

impl InputQueue {
    /// Gives `action` the value `value`, as the last frame ended: the first step to run reads it.
    /// An action that turns goes on turning, from that value.
    pub fn set(&mut self, action: Action, value: f32) {
        self.set_after(action, value, Duration::ZERO);
    }

    /// Gives `action` the value `value`, `after` the end of the last frame, in real time: a time
    /// past the end of the frame to come counts as its end. Changes are given in the order of
    /// their times: one given a time before the last one's takes the last one's.
    pub fn set_after(&mut self, action: Action, value: f32, after: Duration) {
        self.push(action, To::Value(value), after);
    }

    /// Makes `action` turn by `rate` a second of real time from the end of the last frame on, or
    /// stop at 0: an angle that a key held turns, in one change whatever the frames. It turns while
    /// game time is paused too.
    pub fn turn(&mut self, action: Action, rate: f32) {
        self.turn_after(action, rate, Duration::ZERO);
    }

    /// Makes `action` turn by `rate` a second, `after` the end of the last frame, as
    /// [`set_after`](Self::set_after) gives a value.
    pub fn turn_after(&mut self, action: Action, rate: f32, after: Duration) {
        self.push(action, To::Rate(rate), after);
    }

    /// Says that the input of the steps of the next frame that runs any did not come, as a server
    /// does of a player it no longer hears: they read what stood, and [`Input::came`] says that it
    /// is a guess.
    pub fn nothing_came(&mut self) {
        self.missing = true;
    }

    fn push(&mut self, action: Action, to: To, after: Duration) {
        let after = after.max(
            self.arrived
                .last()
                .map_or(Duration::ZERO, |last| last.after),
        );
        if self.arrived.len() >= MAX_CHANGES
            && let Some(last) = self.arrived.iter_mut().rev().find(|last| {
                last.action == action && matches!(last.to, To::Rate(_)) == matches!(to, To::Rate(_))
            })
        {
            last.to = to;
            self.past_the_bound += 1;
            return;
        }
        self.arrived.push(Arrived { action, to, after });
    }

    /// What the frame reads: every action's latest value, and the changes since the last frame.
    pub(crate) fn frame(&self) -> &Input {
        &self.frame
    }

    /// What the step that runs reads.
    pub(crate) fn step(&self) -> &Input {
        &self.step
    }

    /// Gives `action` the value `value` at the point where the run stands, for this frame and for
    /// the next step.
    pub(crate) fn set_now(&mut self, action: Action, value: f32) {
        let standing = of(&self.latest, action)
            .copied()
            .unwrap_or_else(|| Standing::new(action))
            .changed(To::Value(value), self.reached);
        put(&mut self.latest, standing);
        self.frame.moments.push((1.0, standing));
        self.wait(self.position, standing);
    }

    /// Begins a frame that ends at `end` of the run's real time, after `length`: places the changes
    /// that came by `span`.
    pub(crate) fn begin_frame(&mut self, length: Duration, end: Duration, span: &Span) {
        if self.past_the_bound > 0 {
            let changes = std::mem::take(&mut self.past_the_bound);
            tracing::warn!(
                changes,
                "changes of the input are lost: {MAX_CHANGES} waited for this frame already"
            );
        }
        let start = self.reached;
        self.reached = end;
        self.frame = Input::beginning(&self.latest, start, end, true);
        for Arrived { action, to, after } in std::mem::take(&mut self.arrived) {
            let after = after.min(length);
            let standing = of(&self.latest, action)
                .copied()
                .unwrap_or_else(|| Standing::new(action))
                .changed(to, start + after);
            put(&mut self.latest, standing);
            let place = if length.is_zero() {
                0.0
            } else {
                after.div_duration_f32(length)
            };
            self.frame.moments.push((place, standing));
            self.wait(span.place(after), standing);
        }
    }

    /// Keeps `standing`, a change at `(step, place)`, until its step runs. Of the changes of one
    /// action at one place, between which no game time passes, the first and the last alone, so
    /// that a pause, however long, keeps a few.
    fn wait(&mut self, (step, place): (u64, f32), standing: Standing) {
        let mut same = self
            .waiting
            .iter_mut()
            .rev()
            .take_while(|placed| (placed.step, placed.place) == (step, place))
            .filter(|placed| placed.standing.action == standing.action);
        if let Some(last) = same.next()
            && same.next().is_some()
        {
            last.standing = standing;
            return;
        }
        self.waiting.push_back(Placed {
            step,
            place,
            standing,
        });
    }

    /// Begins the step `step`, which ends at `end` of the run's real time: it reads the changes that
    /// fall in it, those of a step that never ran first.
    pub(crate) fn begin_step(&mut self, step: u64, end: Duration) {
        self.step = Input::beginning(&self.stepped, self.step_ended, end, !self.missing);
        while let Some(placed) = self.waiting.pop_front_if(|placed| placed.step <= step) {
            let place = if placed.step < step {
                0.0
            } else {
                placed.place
            };
            put(&mut self.stepped, placed.standing);
            self.step.moments.push((place, placed.standing));
        }
        self.step_ended = end;
    }

    /// Ends the steps of a frame that ran `ran` of them and left game time at `position`: changes
    /// placed past it, in steps dropped, fall there.
    pub(crate) fn end_steps(&mut self, ran: u32, position: (u64, f32)) {
        if ran > 0 {
            self.missing = false;
        }
        self.position = position;
        let past = |placed: &Placed| (placed.step, placed.place) > position;
        if self.waiting.iter().any(past) {
            for placed in std::mem::take(&mut self.waiting) {
                let at = if past(&placed) {
                    position
                } else {
                    (placed.step, placed.place)
                };
                self.wait(at, placed.standing);
            }
        }
    }
}

/// The input over a span of time, read only: a step's in
/// [`fixed_step`](crate::Simulation::fixed_step), the changes that fall in that step's own time;
/// the frame's elsewhere, those since the last frame, on which nothing that happens in the world
/// may rest, as it differs from one machine to another.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Input {
    /// Each action's standing as the span begins.
    before: Vec<Standing>,
    /// Each change in the span, in its order, with its place and what it leaves.
    moments: Vec<(f32, Standing)>,
    /// The real time at which the span begins and ends.
    start: Duration,
    end: Duration,
    came: bool,
}

/// A change of an action within a span ([`Input::changes`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InputChange {
    /// The action.
    pub action: Action,
    /// Its value from then on; the value that it starts turning from, if it turns.
    pub value: f32,
    /// When, from 0 at the start of the span to 1 at its end.
    pub place: f32,
}

impl Input {
    fn beginning(standing: &[Standing], start: Duration, end: Duration, came: bool) -> Self {
        Self {
            before: standing.to_vec(),
            moments: Vec::new(),
            start,
            end,
            came,
        }
    }

    /// What `action` is at the end of the span.
    fn last(&self, action: Action) -> Option<&Standing> {
        let changed = self
            .moments
            .iter()
            .rev()
            .find(|(_, at)| at.action == action);
        changed
            .map(|(_, at)| at)
            .or_else(|| of(&self.before, action))
    }

    /// The value of `action` at the end of the span: 0 for one that never had any.
    pub fn value(&self, action: Action) -> f32 {
        self.last(action).map_or(0.0, |at| at.at(self.end) as f32)
    }

    /// The value of `action` at `place` in the span, from 0 to 1: where the player looked as they
    /// fired. A place out of it counts as the nearest.
    pub fn value_at(&self, action: Action, place: f32) -> f32 {
        let place = place.clamp(0.0, 1.0);
        let mut from = (0.0, of(&self.before, action));
        let mut until = (1.0, self.end);
        for (at, standing) in &self.moments {
            if standing.action != action {
                continue;
            }
            if *at > place {
                until = (*at, standing.since);
                break;
            }
            from = (*at, Some(standing));
        }
        let Some(standing) = from.1 else {
            return 0.0;
        };
        // Game time runs evenly between two changes: the place gives the real time.
        let (first, last) = (standing.since.max(self.start), until.1);
        let whole = until.0 - from.0;
        let part = if whole > 0.0 {
            f64::from((place - from.0) / whole)
        } else {
            0.0
        };
        let (first, last) = (standing.at(first), standing.at(last));
        (first + (last - first) * part) as f32
    }

    /// By how much `action` turns a second at the end of the span; 0 for one that does not.
    pub fn rate(&self, action: Action) -> f32 {
        self.last(action).map_or(0.0, |at| at.rate)
    }

    /// Whether `action` is held at the end of the span: its value is 0.5 or more.
    pub fn held(&self, action: Action) -> bool {
        self.value(action) >= HELD
    }

    /// Whether `action` came to be held within the span, let go since or not.
    pub fn pressed(&self, action: Action) -> bool {
        self.pressed_at(action).is_some()
    }

    /// The place in the span at which `action` first came to be held, if it did.
    pub fn pressed_at(&self, action: Action) -> Option<f32> {
        self.crossed(action, true)
    }

    /// Whether `action` was let go within the span, held again since or not.
    pub fn released(&self, action: Action) -> bool {
        self.crossed(action, false).is_some()
    }

    /// Where `action` first became held, or let go, as `held` says.
    fn crossed(&self, action: Action, held: bool) -> Option<f32> {
        let mut was = of(&self.before, action).map_or(0.0, |at| at.at(self.start) as f32) >= HELD;
        for (place, standing) in &self.moments {
            if standing.action != action {
                continue;
            }
            let is = standing.value as f32 >= HELD;
            if is != was && is == held {
                return Some(*place);
            }
            was = is;
        }
        None
    }

    /// The changes in the span, in their order.
    pub fn changes(&self) -> impl Iterator<Item = InputChange> + '_ {
        self.moments.iter().map(|(place, standing)| InputChange {
            action: standing.action,
            value: standing.value as f32,
            place: *place,
        })
    }

    /// Whether the input of the span came: nothing in it then means that the player's hands did not
    /// move. `false` for a step whose driver never heard them
    /// ([`InputQueue::nothing_came`]): its values are those that stood, a guess.
    pub fn came(&self) -> bool {
        self.came
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Host, HostConfig, Simulation, StepContext};
    use slime_world::World;

    const FIRE: Action = Action::new("fire");
    const LOOK: Action = Action::new("look");
    const MS: Duration = Duration::from_millis(1);

    /// Keeps the input of each step, of 10 ms.
    #[derive(Default)]
    struct Steps(Vec<Input>);

    impl Simulation for Steps {
        fn fixed_step(&mut self, ctx: &mut StepContext<'_>, _world: &mut World) {
            self.0.push(ctx.input().clone());
        }
    }

    fn host() -> Host {
        Host::new(&HostConfig {
            fixed_step: 10 * MS,
            ..HostConfig::default()
        })
    }

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-5
    }

    #[test]
    fn a_step_reads_where_the_player_looked_as_they_fired() {
        let (mut host, mut steps) = (host(), Steps::default());
        let input = host.input_mut();
        input.set(LOOK, 1.0);
        input.turn_after(LOOK, 100.0, 2 * MS);
        input.set_after(FIRE, 1.0, 6 * MS);
        input.turn_after(LOOK, 0.0, 8 * MS);
        host.frame(&mut steps, 10 * MS);
        let step = &steps.0[0];
        let fired = step.pressed_at(FIRE).expect("fired");
        assert!(near(fired, 0.6));
        assert!(near(step.value_at(LOOK, fired), 1.4));
        for (place, value) in [(-1.0, 1.0), (0.1, 1.0), (0.8, 1.6), (1.0, 1.6), (2.0, 1.6)] {
            let read = step.value_at(LOOK, place);
            assert!(near(read, value), "{place}: {read}");
        }
        assert!(near(step.value(LOOK), 1.6));
        assert_eq!(step.value_at(Action::new("never given"), 0.5), 0.0);
    }

    #[test]
    fn a_button_put_down_and_let_go_in_one_step_is_both_and_not_held() {
        let (mut host, mut steps) = (host(), Steps::default());
        host.input_mut().set_after(FIRE, 1.0, 2 * MS);
        host.input_mut().set_after(FIRE, 0.0, 4 * MS);
        host.frame(&mut steps, 20 * MS);
        let step = &steps.0[0];
        assert!(step.pressed(FIRE) && step.released(FIRE) && !step.held(FIRE));
        assert_eq!(step.changes().count(), 2);
        let step = &steps.0[1];
        assert!(!step.pressed(FIRE) && !step.released(FIRE) && !step.held(FIRE));
    }

    /// Changes come in the order given, a time past the frame's end counting as its end, one
    /// before the last's as the last's.
    #[test]
    fn times_out_of_order_or_out_of_the_frame_are_brought_back() {
        let (mut host, mut steps) = (host(), Steps::default());
        host.input_mut().set_after(FIRE, 1.0, 5 * MS);
        host.input_mut().set_after(LOOK, 1.0, 3 * MS);
        host.input_mut().set_after(LOOK, 2.0, 99 * MS);
        host.frame(&mut steps, 10 * MS);
        let changes: Vec<(f32, f32)> = steps.0[0]
            .changes()
            .map(|change| (change.place, change.value))
            .collect();
        assert_eq!(changes, [(0.5, 1.0), (0.5, 1.0)]);
        host.frame(&mut steps, 10 * MS);
        let changes: Vec<f32> = steps.0[1].changes().map(|change| change.place).collect();
        assert_eq!(changes, [0.0], "the frame's end begins the next step");
    }

    /// However long a pause, what comes in it keeps two changes of an action: a key put down and
    /// let go is seen, once.
    #[test]
    fn a_pause_keeps_the_first_and_the_last_change_of_each_action() {
        let (mut host, mut steps) = (host(), Steps::default());
        host.control_mut().pause();
        for _ in 0..100 {
            host.input_mut().set(FIRE, 1.0);
            host.input_mut().set_after(FIRE, 0.0, 5 * MS);
            host.frame(&mut steps, 10 * MS);
        }
        assert_eq!(host.control().input.waiting.len(), 2);
        host.control_mut().resume();
        host.frame(&mut steps, 10 * MS);
        assert!(steps.0[0].pressed(FIRE) && !steps.0[0].held(FIRE));
    }

    /// The steps that a slow frame drops lose no change: the next step reads them.
    #[test]
    fn what_fell_in_steps_dropped_is_read_by_the_next_step() {
        let mut host = Host::new(&HostConfig {
            fixed_step: 10 * MS,
            max_fixed_steps_per_frame: 2,
            ..HostConfig::default()
        });
        let mut steps = Steps::default();
        host.input_mut().set_after(FIRE, 1.0, 45 * MS);
        host.frame(&mut steps, 60 * MS);
        assert_eq!(steps.0.len(), 2);
        assert!(steps.0.iter().all(|step| !step.pressed(FIRE)));
        host.frame(&mut steps, 10 * MS);
        assert_eq!(steps.0[2].pressed_at(FIRE), Some(0.0));
    }

    #[test]
    fn past_its_bound_the_queue_keeps_each_actions_last_change() {
        let (mut host, mut steps) = (host(), Steps::default());
        for value in 0..MAX_CHANGES + 10 {
            host.input_mut().set(LOOK, value as f32);
        }
        assert_eq!(host.control().input.arrived.len(), MAX_CHANGES);
        host.frame(&mut steps, 10 * MS);
        assert_eq!(steps.0[0].value(LOOK), (MAX_CHANGES + 9) as f32);
    }
}
