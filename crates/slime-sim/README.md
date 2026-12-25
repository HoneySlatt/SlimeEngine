# slime-sim

The simulation's host: what runs a game's rules in fixed steps, without a window, a GPU or an
interface in its build.

## Status

A run is a value: a process holds as many as it wants. The phases of a frame, game time that
pauses, slows down and steps, the input as data and the bounded queue of commands work. A frame
still follows [ADR-0107](../../docs/adr/0107-the-execution-model.md)'s order:
[ADR-0364](../../docs/adr/0364-the-world-changes-in-its-steps-and-by-commands-between-two-of-them.md)'s,
in which `update` no longer writes the world, comes with
[M7.2b1](../../docs/stage-7.md#m72b1--steps-and-commands-alone-change-the-world).

## Role

- Holds the trait that a game's rules implement, `Simulation`, and what each of its methods
  receives, `SimulationContext`.
- Owns what a run holds: the world (`slime-world`), real time and game time, the input, the commands
  queued, and the decision to stop. Two runs share nothing.
- Runs the first four phases of a frame: the commands, the fixed steps, the update, the world's
  transforms. What drives the host says when a frame runs and how much time it represents.
- Lets other threads ask a run for a frame or stop it, by handles that reach that run alone.

`slime-app` drives a host for a game's program, and adds the window, the GPU, the presentation, the
development channel and the process's termination signals. A test, a server or a tool drives one
itself.

## Entry points

```rust
use slime_sim::{Host, HostConfig, KeyCode, Simulation, SimulationContext};
use slime_world::World;

/// Counts the steps during which W is held.
#[derive(Default)]
struct Walk {
    steps: u32,
}

impl Simulation for Walk {
    fn fixed_step(&mut self, ctx: &mut SimulationContext<'_>, _world: &mut World) {
        self.steps += u32::from(ctx.input().keys().held(KeyCode::KeyW));
    }
}

let config = HostConfig::default();
let (mut host, mut walk) = (Host::new(&config), Walk::default());
host.start(&mut walk).expect("it starts");
host.input_mut().keys_mut().press(KeyCode::KeyW);
for _ in 0..3 {
    host.frame(&mut walk, config.fixed_step);
}
host.stop(&mut walk);
assert_eq!(walk.steps, 3);
```

- `Simulation`: a game's rules. Every method has a default; `()` is a game with none.
- `Host`: a run. `new`, `start`, `frame`, `stop`, and what its driver reads between two frames:
  `ending`, before each, says whether to go on. After `stop`, `take_error` gives the error of a run
  that failed.
- `Control`: what a presentation, a tool or a test acts on, reached by `Host::control_mut`: both
  times, the pause and the speed, `send` for a command, `request_exit`.
- `Input` and `Buttons`: the keys and mouse buttons held, and those that changed since the last
  frame, named by `KeyCode` and `MouseButton`, which are `slime-input`'s.
- `Waker` and `Stopper`: a frame asked for, or the run stopped, from any thread.
- `time`: real time, game time and the fixed step.

## Depends on

- `slime-world`: the world that a run owns, and its commands.
- `slime-input`, for `KeyCode` and `MouseButton` alone. It depends on nothing, but leaves the
  engine with uwui
  ([ADR-0296](../../docs/adr/0296-slime-color-stays-in-the-engine-uwui-its-own-colour-slime-input-leaves-with-uwui.md)):
  the link goes when an input becomes the value of a named action, at
  [M7.2b1](../../docs/stage-7.md#m72b1--steps-and-commands-alone-change-the-world).
- `thiserror` and `tracing`.

## Must not

- Depend on a window, a GPU, uwui or the development channel, whatever its features: a server builds
  this crate, and `scripts/check.sh` checks it.
- Hold a state for the process: what the whole process hears, a termination signal, is its driver's
  to pass on, through a `Stopper`.
- Read a clock: its driver says how much time a frame represents.
