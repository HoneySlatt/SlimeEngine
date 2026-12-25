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
    /// Whether it came while game time stood still.
    still: bool,
    /// Whether it says where the action stands as game time runs again, rather than a change that
    /// the player made.
    carried: bool,
}

/// How a frame's real time becomes game time, by which its changes are placed in steps.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Span {
    /// The step that game time stands in as the frame begins, and how far in it.
    pub(crate) step: u64,
    pub(crate) into: Duration,
    /// The length of a step.
    pub(crate) length: Duration,
    /// The speed of game time, whether it runs or not.
    pub(crate) speed: f64,
    /// Whether game time runs in the frame.
    pub(crate) runs: bool,
    /// The real time run at that speed as the frame begins.
    pub(crate) run: Duration,
}

impl Span {
    /// The step, and the place in it, of what happens `after` the frame's start.
    pub(crate) fn place(&self, after: Duration) -> (u64, f32) {
        let game = if self.runs {
            let ran = self.run.saturating_add(after);
            scaled(ran, self.speed).saturating_sub(scaled(self.run, self.speed))
        } else {
            Duration::ZERO
        };
        let at = (self.into + game).as_nanos();
        let length = self.length.as_nanos();
        let steps = u64::try_from(at / length).unwrap_or(u64::MAX);
        let place = (at % length) as f64 / length as f64;
        (self.step.saturating_add(steps), place as f32)
    }

    /// How long after the frame's start its step `index`, counted from 0, ends, in real time: up to
    /// a rounding after the frame's end, so that a step ends at one moment whatever the frames; the
    /// end of the frame, `whole`, for a step that game time did not bring.
    pub(crate) fn step_end(&self, index: u32, whole: Duration) -> Duration {
        if !self.runs {
            return whole;
        }
        let ran = scaled(self.run, self.speed);
        let game = (ran + self.length * (index + 1)).saturating_sub(self.into);
        scaled(game, self.speed.recip()).saturating_sub(self.run)
    }

    /// How many seconds of real time a step lasts at this speed.
    pub(crate) fn pace(&self) -> f64 {
        self.length.as_secs_f64() / self.speed
    }
}

/// Where what drives a run puts the values of the game's actions, and where the run keeps them
/// until the step that reads them: `slime-app` puts there what its table makes of the keys, a test
/// or a server its script ([`Host::input_mut`](crate::Host::input_mut)).
///
/// A change is given with when it came, from which the host works out the step whose span of game
/// time holds it, and its place there. So the same changes at the same times give the same steps
/// the same input, however many frames ran meanwhile. One that comes while game time stands still,
/// paused or held, belongs to the steps asked for meanwhile, at the place where game time stands.
/// As game time runs again, those that no step read are forgotten, but where they leave each
/// action: a key held stays held, and one struck during a pause does nothing after it. Of several
/// changes of one action at one place, the first and the last are kept.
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
    /// Whether game time stood still in the last frame.
    stood: bool,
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
        self.frame.push(1.0, &standing, 0.0, false);
        self.frame.after = courses(&self.latest, self.reached, 1.0);
        self.wait(self.position, standing, self.stood);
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
        if span.runs && self.stood {
            self.run_again(start);
        }
        self.stood = !span.runs;
        let seconds = length.as_secs_f64();
        self.frame = Input::beginning(&self.latest, start, seconds, true);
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
            self.frame.push(place, &standing, seconds, false);
            self.wait(span.place(after), standing, !span.runs);
        }
        self.frame.after = courses(&self.latest, end, 1.0);
    }

    /// Forgets what came while game time stood still and no step read, as it runs again from `now`
    /// of the run's real time, but where that leaves each action, and how far those that turn went.
    fn run_again(&mut self, now: Duration) {
        let mut moved: Vec<Action> = Vec::new();
        self.waiting.retain(|placed| {
            if placed.still {
                moved.push(placed.standing.action);
            }
            !placed.still
        });
        self.carry(now, &moved);
    }

    /// Carries the actions that turn to where they stand now, as steps asked for while game time
    /// stands still begin: no step ran while they turned.
    pub(crate) fn carry_turning(&mut self) {
        self.carry(self.reached, &[]);
    }

    /// Says, where game time stands, what each action that turns is at `now` of the run's real
    /// time, and each of `moved`: no step read how it went there.
    fn carry(&mut self, now: Duration, moved: &[Action]) {
        let (step, place) = self.position;
        for standing in &self.latest {
            if standing.rate != 0.0 || moved.contains(&standing.action) {
                self.waiting.push_back(Placed {
                    step,
                    place,
                    standing: Standing {
                        value: standing.at(now),
                        since: now,
                        ..*standing
                    },
                    still: false,
                    carried: true,
                });
            }
        }
    }

    /// Keeps `standing`, a change at `(step, place)`, until its step runs, `still` when game time
    /// stands still as it comes. Of the changes of one
    /// action at one place, between which no game time passes, the first and the last alone, so
    /// that a pause, however long, keeps a few.
    fn wait(&mut self, (step, place): (u64, f32), standing: Standing, still: bool) {
        let mut same = self
            .waiting
            .iter_mut()
            .rev()
            .take_while(|placed| (placed.step, placed.place) == (step, place))
            .filter(|placed| placed.standing.action == standing.action && !placed.carried);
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
            still,
            carried: false,
        });
    }

    /// Begins the step `step`, which ends at `end` of the run's real time and lasts `seconds` of
    /// it: it reads the changes that fall in it.
    pub(crate) fn begin_step(&mut self, step: u64, end: Duration, seconds: f64) {
        self.step = Input::beginning(&self.stepped, self.step_ended, seconds, !self.missing);
        while let Some(placed) = self.waiting.pop_front_if(|placed| placed.step <= step) {
            put(&mut self.stepped, placed.standing);
            self.step
                .push(placed.place, &placed.standing, seconds, placed.carried);
        }
        self.step.after = courses(&self.stepped, end, seconds);
        self.step_ended = end;
    }

    /// Ends the steps of a frame that ran `ran` of them and left game time at `position`: changes
    /// placed past it, in steps `dropped`, fall there, and what turned meanwhile stands there where
    /// it is now.
    pub(crate) fn end_steps(&mut self, ran: u32, position: (u64, f32), dropped: bool) {
        if ran > 0 {
            self.missing = false;
        }
        self.position = position;
        let past = |placed: &Placed| (placed.step, placed.place) > position;
        if self.waiting.iter().any(past) {
            for placed in &mut self.waiting {
                if past(placed) {
                    (placed.step, placed.place) = position;
                }
            }
        }
        if dropped {
            self.carry_turning();
        }
    }
}

/// Where an action stands from a place in a span on, and how it moves.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Course {
    action: Action,
    /// Its value at that place.
    value: f64,
    /// By how much it would turn over a whole span.
    slope: f64,
}

/// Where every action of `all` stands at `time`, in a span that lasts `seconds`.
fn courses(all: &[Standing], time: Duration, seconds: f64) -> Vec<Course> {
    let course = |standing: &Standing| Course {
        action: standing.action,
        value: standing.at(time),
        slope: f64::from(standing.rate) * seconds,
    };
    all.iter().map(course).collect()
}

/// A change within a span.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Moment {
    place: f32,
    course: Course,
    /// Whether it says where the action stands as game time runs again after a pause, rather than a
    /// change that the player made.
    carried: bool,
}

/// The input over a span of time, read only: a step's in
/// [`fixed_step`](crate::Simulation::fixed_step), the changes that fall in that step's own time;
/// the frame's elsewhere, those since the last frame, on which nothing that happens in the world
/// may rest, as it differs from one machine to another. It holds values and places, and no time.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Input {
    /// Where each action stands as the span begins.
    before: Vec<Course>,
    /// Each change in the span, in its order.
    moments: Vec<Moment>,
    /// Where each action stands as the span ends.
    after: Vec<Course>,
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
    /// The span that begins at `start` with `standing`, and lasts `seconds`.
    fn beginning(standing: &[Standing], start: Duration, seconds: f64, came: bool) -> Self {
        Self {
            before: courses(standing, start, seconds),
            moments: Vec::new(),
            after: Vec::new(),
            came,
        }
    }

    fn push(&mut self, place: f32, standing: &Standing, seconds: f64, carried: bool) {
        self.moments.push(Moment {
            place,
            course: Course {
                action: standing.action,
                value: standing.value,
                slope: f64::from(standing.rate) * seconds,
            },
            carried,
        });
    }

    /// The value of `action` at the end of the span: 0 for one that never had any.
    pub fn value(&self, action: Action) -> f32 {
        let after = self.after.iter().find(|course| course.action == action);
        after.map_or(0.0, |course| course.value as f32)
    }

    /// The value of `action` at `place` in the span, from 0 to 1: where the player looked as they
    /// fired. A place out of it counts as the nearest.
    pub fn value_at(&self, action: Action, place: f32) -> f32 {
        if place >= 1.0 {
            return self.value(action);
        }
        let place = place.max(0.0);
        let changed = self
            .moments
            .iter()
            .rev()
            .find(|moment| moment.course.action == action && moment.place <= place)
            .map(|moment| (moment.place, moment.course));
        let before = || self.before.iter().find(|course| course.action == action);
        let Some((from, course)) = changed.or_else(|| Some((0.0, *before()?))) else {
            return 0.0;
        };
        (course.value + course.slope * f64::from(place - from)) as f32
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

    /// Where the player first held `action`, or let it go, as `held` says.
    fn crossed(&self, action: Action, held: bool) -> Option<f32> {
        let before = self.before.iter().find(|course| course.action == action);
        let mut was = before.map_or(0.0, |course| course.value as f32) >= HELD;
        for moment in &self.moments {
            if moment.course.action != action {
                continue;
            }
            let is = moment.course.value as f32 >= HELD;
            if is != was && is == held && !moment.carried {
                return Some(moment.place);
            }
            was = is;
        }
        None
    }

    /// The changes that the player made in the span, in their order.
    pub fn changes(&self) -> impl Iterator<Item = InputChange> + '_ {
        let made = self.moments.iter().filter(|moment| !moment.carried);
        made.map(|moment| InputChange {
            action: moment.course.action,
            value: moment.course.value as f32,
            place: moment.place,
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

    /// Steps dropped read nothing, and the look turned meanwhile: the step after them reads where
    /// the player looked as they fired, not where the last step left it.
    #[test]
    fn after_steps_dropped_a_step_reads_where_the_player_looked_as_they_fired() {
        // The key put down before the long frame, or within one of the steps that it drops.
        for (down, look) in [(0, 0.205), (150, 0.055)] {
            let (mut host, mut steps) = (host(), Steps::default());
            host.input_mut().turn_after(LOOK, 1.0, down * MS);
            host.frame(&mut steps, 200 * MS);
            assert_eq!(steps.0.len(), 8, "twelve are dropped");
            host.input_mut().set_after(FIRE, 1.0, 5 * MS);
            host.frame(&mut steps, 10 * MS);
            let step = &steps.0[8];
            let fired = step.pressed_at(FIRE).expect("fired");
            let read = step.value_at(LOOK, fired);
            assert!(near(read, look), "down at {down} ms: {read}, not {look}");
            assert!(near(step.value(LOOK), look + 0.005));
        }
    }

    /// The look turns while game time is paused: a step asked for then reads it where it is.
    #[test]
    fn a_step_asked_for_in_a_pause_reads_where_the_player_looks_then() {
        let (mut host, mut steps) = (host(), Steps::default());
        host.input_mut().turn(LOOK, 1.0);
        host.frame(&mut steps, 10 * MS);
        host.control_mut().pause();
        for _ in 0..10 {
            host.frame(&mut steps, 100 * MS);
        }
        host.input_mut().set(FIRE, 1.0);
        host.control_mut().step();
        host.frame(&mut steps, Duration::ZERO);
        let step = &steps.0[1];
        let fired = step.pressed_at(FIRE).expect("fired");
        let read = step.value_at(LOOK, fired);
        assert!(near(read, 1.01), "{read}");
        assert!(near(step.value(LOOK), 1.01));
    }

    /// However long a pause, what comes in it keeps two changes of an action: the step asked for
    /// meanwhile sees a key put down and let go, once.
    #[test]
    fn a_pause_keeps_the_first_and_the_last_change_of_each_action_for_the_step_asked() {
        let (mut host, mut steps) = (host(), Steps::default());
        host.control_mut().pause();
        for _ in 0..100 {
            host.input_mut().set(FIRE, 1.0);
            host.input_mut().set_after(FIRE, 0.0, 5 * MS);
            host.frame(&mut steps, 10 * MS);
        }
        assert_eq!(host.control().input.waiting.len(), 2);
        host.control_mut().step();
        host.frame(&mut steps, 10 * MS);
        assert!(steps.0[0].pressed(FIRE) && !steps.0[0].held(FIRE));
    }

    /// What the player struck while game time stood still, paused or held, does nothing once it
    /// runs again; what they hold still, they hold, and what turned meanwhile stands where it is.
    #[test]
    fn what_was_struck_while_game_time_stood_still_is_forgotten_as_it_runs_again() {
        for held in [false, true] {
            let (mut host, mut steps) = (host(), Steps::default());
            let walk = Action::new("walk");
            host.input_mut().turn(LOOK, 10.0);
            host.frame(&mut steps, 4 * MS);
            match held {
                true => host.control_mut().hold(true),
                false => host.control_mut().pause(),
            }
            host.input_mut().set(FIRE, 1.0);
            host.input_mut().set_after(FIRE, 0.0, MS);
            host.input_mut().set_after(walk, 1.0, 2 * MS);
            host.frame(&mut steps, 100 * MS);
            host.control_mut().hold(false);
            host.control_mut().resume();
            host.frame(&mut steps, 6 * MS);
            let [step] = &steps.0[..] else {
                panic!("one step: {}", steps.0.len());
            };
            assert!(!step.pressed(FIRE) && !step.released(FIRE));
            assert!(step.held(walk) && !step.pressed(walk));
            assert_eq!(step.changes().count(), 1, "the turn begun before");
            // The look turned through the pause, within the step: where each moment had it.
            for (place, look) in [(0.0, 0.0), (0.2, 0.02), (0.5, 1.05), (1.0, 1.1)] {
                let read = step.value_at(LOOK, place);
                assert!(near(read, look), "{place}: {read}, held: {held}");
            }
        }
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
