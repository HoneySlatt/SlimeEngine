//! A game's rules (`docs/adr/0121-a-game-as-a-simulation-and-a-presentation.md`): the trait that a
//! game implements, which a host runs.

use std::path::Path;

use slime_world::{Command, World};

use crate::command::{Arrival, GameCommand};
use crate::host::{SimulationContext, StepContext};

/// The error that a game returns from a [`Simulation::start`] when it cannot start, or passes to
/// [`Control::exit_with_error`](crate::Control::exit_with_error) to stop a run: any error type,
/// boxed. The `?` operator converts other errors into it, and so does `.into()` for a message
/// (`Err("no save file".into())`).
pub type AppError = Box<dyn std::error::Error + Send + Sync>;

/// A game's rules: what changes its world, on game time, from the input given as data
/// (`docs/adr/0121-a-game-as-a-simulation-and-a-presentation.md`). It has no GPU and no window, and
/// does not end the process: it asks its host to stop ([`SimulationContext::request_exit`]), and
/// the host decides what stopping means. The game's program runs it with its presentation
/// (`slime_app::run`); a test, a server or a tool runs it alone ([`Host`](crate::Host)).
///
/// **The world changes in two places only**
/// (`docs/adr/0364-the-world-changes-in-its-steps-and-by-commands-between-two-of-them.md`): within
/// a fixed step, and by commands applied between two steps. So what a game shows at each image, on
/// a fast machine or a slow one, changes nothing of what happens in it.
///
/// Every method has a default that does nothing. A host calls, in the phases of a frame:
///
/// 1. [`start`](Self::start), once, before the first frame;
/// 2. for each frame, [`fixed_step`](Self::fixed_step) once per fixed step of game time due in that
///    frame (zero or more times), each after what arrived for it ([`arrived`](Self::arrived)); then
///    [`update`](Self::update) once, which reads the world and sends commands; then
///    [`apply`](Self::apply) and [`command`](Self::command) for each command that waits. The host
///    then computes the world's transforms, and the presentation reads the world;
/// 3. [`stop`](Self::stop), once, after the last frame, if the run started and did not panic.
///
/// A step reads time and the input from its [`StepContext`] alone, never a clock, and no randomness
/// of the system: so that a run can be replayed, as Stage 7 builds
/// (`docs/adr/0345-the-engines-runtime-beside-uwuis-stages-its-design-and-a-trial-first.md`).
///
/// ```
/// use slime_sim::{Host, HostConfig, Simulation, StepContext};
/// use slime_world::World;
///
/// /// Counts the steps of game time.
/// #[derive(Default)]
/// struct Clock {
///     steps: u32,
/// }
///
/// impl Simulation for Clock {
///     fn fixed_step(&mut self, _ctx: &mut StepContext<'_>, _world: &mut World) {
///         self.steps += 1;
///     }
/// }
///
/// let (mut host, mut clock) = (Host::new(&HostConfig::default()), Clock::default());
/// host.start(&mut clock).expect("it starts");
/// let step = HostConfig::default().fixed_step;
/// host.control_mut().set_speed(0.5);
/// for _ in 0..4 {
///     host.frame(&mut clock, step);
/// }
/// assert_eq!(clock.steps, 2, "at half the speed, a step every other frame");
/// ```
///
/// An update that writes the world does not compile:
///
/// ```compile_fail,E0596
/// use slime_sim::{Simulation, SimulationContext};
/// use slime_world::World;
///
/// struct Hasty;
///
/// impl Simulation for Hasty {
///     fn update(&mut self, _ctx: &mut SimulationContext<'_>, world: &World) {
///         world.spawn();
///     }
/// }
/// ```
pub trait Simulation {
    /// Called once, before the first frame: where a simulation puts its world in the host's, when
    /// it built it beforehand. In a windowed run, after the window and the GPU are open; neither
    /// the simulation nor the presentation runs a frame when this method or the presentation's
    /// `start` fails.
    ///
    /// # Errors
    ///
    /// A simulation returns an error when it cannot start: no frame runs, neither `stop` is called,
    /// and `slime_app::run` returns `RunError::Init` with this error.
    fn start(
        &mut self,
        ctx: &mut SimulationContext<'_>,
        world: &mut World,
    ) -> Result<(), AppError> {
        let _ = (ctx, world);
        Ok(())
    }

    /// Called as a fixed step begins, before [`fixed_step`](Self::fixed_step), for each thing that
    /// work in the background handed over ([`Arrivals::send`](crate::Arrivals::send)), in the order
    /// sent; or in a frame that runs no step because the game holds game time, as while a zone
    /// loads: [`StepContext::steps`] is then the step to come, and the input the last step's. What
    /// it puts in the world is drawn there at once. The default lets it go.
    fn arrived(&mut self, ctx: &mut StepContext<'_>, world: &mut World, arrival: Arrival) {
        let _ = (ctx, world, arrival);
    }

    /// Called once per fixed step of game time. The step lasts [`StepContext::step`] of game time,
    /// whatever the speed, and reads the input that falls in it. What it moves in the world is
    /// drawn between where it was before the step and where the step leaves it
    /// ([`World::interpolated_transform`]).
    fn fixed_step(&mut self, ctx: &mut StepContext<'_>, world: &mut World) {
        let _ = (ctx, world);
    }

    /// Called once per frame, after the frame's fixed steps, while game time is paused too: what a
    /// game decides at each image, a menu, a camera. It reads the world, and changes it by the
    /// commands that it sends ([`SimulationContext::send`]), applied before the image is drawn. A
    /// key that acts within the game's rules is read by [`fixed_step`](Self::fixed_step) instead,
    /// which misses none.
    fn update(&mut self, ctx: &mut SimulationContext<'_>, world: &World) {
        let _ = (ctx, world);
    }

    /// Carries out `command`, one of the game's own ([`GameCommand::read`]), sent as those of the
    /// engine are and applied in their order: it may replace the whole world, as a run started
    /// again does.
    ///
    /// # Errors
    ///
    /// Why the command is refused, which leaves the world as it was: by default, that the game has
    /// no such command.
    fn command(
        &mut self,
        ctx: &mut SimulationContext<'_>,
        world: &mut World,
        command: &GameCommand,
    ) -> Result<(), AppError> {
        let _ = (ctx, world);
        Err(format!("the game has no command `{}`", command.name()).into())
    }

    /// Called once, after the last frame, however the run stopped, unless it did not start, it
    /// panicked, or the process ends before the run stops (see `slime_app::run`): a game saves
    /// its run here. After a panic, in the game's code or the engine's, it is not called, so that
    /// the state that panicked is never written over the last good save: the run returns
    /// `RunError::Panicked`, and a player loses what they did since
    /// their last save
    /// (`docs/adr/0298-a-panic-ends-a-run-without-stop-the-same-rule-in-both-hosts.md`).
    fn stop(&mut self, ctx: &mut SimulationContext<'_>, world: &mut World) {
        let _ = (ctx, world);
    }

    /// Saves the run in `world` to `file`, as a game saves its own runs: what a tool that drives
    /// the game asks through the development channel, between two steps
    /// (`docs/adr/0122-the-development-channel.md`, `docs/adr/0125-saves-per-scene.md`).
    ///
    /// # Errors
    ///
    /// Why the run is not saved: by default, that the game does not save its runs.
    fn save(&mut self, world: &World, file: &Path) -> Result<(), AppError> {
        let _ = (world, file);
        Err("the game does not save its runs".into())
    }

    /// Loads the run of the save in `file` in place of the run in `world`, as a game resumes its
    /// own saves: what a tool asks as for [`save`](Self::save). A save that the game does not
    /// resume leaves the run as it is.
    ///
    /// # Errors
    ///
    /// Why the save is not loaded: by default, that the game does not save its runs.
    fn load(
        &mut self,
        ctx: &mut SimulationContext<'_>,
        world: &mut World,
        file: &Path,
    ) -> Result<(), AppError> {
        let _ = (ctx, world, file);
        Err("the game does not save its runs".into())
    }

    /// Applies `command`, one of the engine's, which the simulation's update, the presentation, the
    /// dev overlay or a tool sent, between two steps, before the commands that follow it: by
    /// default, to the world, for good ([`World::carry_out`]). A game whose input follows the
    /// world, where a tool made the player look, sets it here ([`SimulationContext::set_input`]).
    /// An editor makes the command a step of its history, which undoes
    /// (`docs/adr/0135-the-editors-program.md`).
    ///
    /// # Errors
    ///
    /// Why the command is refused, which leaves the world as it was: by default, the world's
    /// refusal ([`WorldError`](slime_world::WorldError)).
    fn apply(
        &mut self,
        ctx: &mut SimulationContext<'_>,
        world: &mut World,
        command: &Command,
    ) -> Result<(), AppError> {
        let _ = ctx;
        world.carry_out(command).map_err(Into::into)
    }

    /// The library of scenes through which the commands that a tool sends place prefabs, as an
    /// editor's Play sends the steps made while the game runs
    /// (`docs/adr/0165-editing-while-playing.md`): a game that keeps one gives it, so that a prefab
    /// placed in the editor while it plays is placed in its world too. By default, none, which
    /// refuses those commands.
    fn scenes(&mut self) -> Option<&mut slime_world::SceneLibrary> {
        None
    }
}

/// A game with no rules, as a program that only draws.
impl Simulation for () {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Host, HostConfig};

    #[test]
    fn a_simulation_that_does_not_save_its_runs_refuses_to_save_or_load_one() {
        let mut host = Host::new(&HostConfig::default());
        let file = Path::new("run.toml");
        for refused in [().save(host.world(), file), host.load(&mut (), file)] {
            let refused = refused.expect_err("refused");
            assert_eq!(refused.to_string(), "the game does not save its runs");
        }
        assert!(!file.exists(), "nothing written");
    }
}
