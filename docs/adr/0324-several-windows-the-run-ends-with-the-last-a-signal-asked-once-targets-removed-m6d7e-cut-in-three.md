# 0324. Several windows: the run ends with the last, a signal asked once, targets removed; M6d.7e cut in three

- Status: Accepted; supersedes in part
  [0270](0270-uwuis-desktop-host-on-a-windowing-layer-of-its-own-cut-by-platform-m6d7-cut-in-six.md)
  (what M6d.7e delivers),
  [0256](0256-each-root-on-its-target-each-target-its-input-the-active-target-m6d5c3-cut-in-two.md)
  (the notifications' target, the active target once its target is removed) and
  [0264](0264-the-lifecycle-before-each-targets-size-a-lost-surface-made-again-within-a-budget-m6d5e-cut-in-two.md)
  (a target removed); superseded in part by
  [0326](0326-uwuis-bar-in-a-frame-of-its-own-the-kinds-of-a-point-m6d7e2-cut-in-three.md) (what M6d.7e2 delivers) and
  [0361](0361-an-application-without-a-window-on-macos-alone-its-usual-menus-the-systems-full-screen.md) (the run ends with the last window, on macOS)
- Date: 2026-12-13

## Context

[ADR-0270](0270-uwuis-desktop-host-on-a-windowing-layer-of-its-own-cut-by-platform-m6d7-cut-in-six.md)
gave M6d.7e, the last part of M6d.7: a bar drawn by uwui where the compositor draws none, Weston
and Mutter; Windows' and macOS's bars given a place in uwui's layout; several windows, a target
removed, a layer's own target. [`debt.md`](../debt.md) added the Wayland outputs and seats that
come during a run, the display's period from the outputs' modes, and a test of the host's device
let go of before its window. [ADR-0322](0322-a-windows-window-covered-by-others-chromiums-rule-borderless-displays-a-net-while-held.md)
gave it one thread for the process that tells which windows others cover, on Windows.

The facts, read on 2026-12-13 in the repository:

- `uwui-windowing`'s API, its core (`running`) and its three layers hold one window. On Windows,
  what belongs to the run is the window's: the host lent to the window's procedure, the depth of
  Win32's modal loop, a panic held, the waker's and the deadline's messages, the signal's thread,
  the cover's thread and the cloak's hook.
- `uwui-desktop`'s device keeps the window's raw handles to make its surface again after a loss;
  its pacing, trace, budgets and requests are the one window's, on `TargetId::MAIN`.
- uwui knows several targets, each with its roots, layers, input, size and frames, but removes
  none: what it keeps of one lasts as long as the interface, and an event or a size given on any
  number makes a target. The notifications stand on `TargetId::MAIN`.
- macOS's layer comes at M6d.7d, now after M6d.7e
  ([`PLAN.md`](../PLAN.md)).

The facts, read on 2026-12-13 in current sources (survey kept outside the repository):

- **When a run ends.** Zed's GPUI quits as its last window closes but on macOS
  (`QuitMode::LastWindowClosed`); Slint's `run_event_loop`, GTK 4's application and SDL 3
  (`SDL_HINT_QUIT_ON_LAST_WINDOW_CLOSE`, on by default) as well; winit leaves it to the
  application; Chromium keeps a count of what holds the process alive.
- **A termination signal.** SDL 3 turns SIGINT and SIGTERM into one request to quit for the
  application; Chromium takes SIGTERM as the session's end.
- **One device.** GPUI makes every window's surface on the first window's instance and one device,
  checking each surface against its adapter.
- **Pacing.** GPUI paces each Wayland surface by its own frame callback, each X11 window by a timer,
  and every Windows window by one thread that waits for `DwmFlush`; Chromium and Firefox run one
  thread of the vertical blank for the process.
- **Covered windows.** Chromium's tracker on Windows is one thread for every root window of the
  process, its hooks registered with the first and let go of with the last.
- **Wayland's globals.** Outputs and seats come and go with the hardware; GPUI and
  smithay-client-toolkit bind them as they come and forget them as they go; GPUI reads an output's
  refresh from its current mode, zero for none.

A challenge of a first design found the faults that the decisions below answer: a lost device
remade on a closed window's handles; on Windows, a wake, Ctrl+C and a panic held lost with the
first window, and a drag of one window freezing the others; `stop` reached after the targets went;
removed targets made again by an event; the notifications shown nowhere once the first window
closes; a window's open or close missed while Win32's or AppKit's own loop holds the thread; one
step and one wake of the signal per window and per refresh.

## Decision

**M6d.7e cut in three**, the owner's choices of 2026-12-13:

- **M6d.7e1a — Several windows on Linux.** uwui's targets removed; the layer's API and the host for
  several windows; Wayland and X11 with several windows; Wayland's outputs and seats followed, and
  the display's period read from the output that the window is in step with. Windows keeps one
  window meanwhile: a second one fails to open, which the application is told.
- **M6d.7e1b — Several windows on Windows.** The layer's state of the run apart from each window's,
  the waker's and the deadline's messages on a window of messages alone that lives for the run, one
  thread of the vertical blank for each display in use, one cover's thread for the process that
  follows every window of the host, the program's own windows among those that cover.
- **M6d.7e2 — uwui's bar.** A bar, its title, buttons and edges drawn by uwui under Weston and
  Mutter, through [ADR-0255](0255-the-clipboard-through-the-outputs-and-the-hosts-questions.md)'s
  kinds of a point; Windows' bar given a place in uwui's layout. macOS's bar comes with its layer,
  at M6d.7d. A layer's own target, a menu or a tooltip in a window of its own, waits for its reader,
  as [ADR-0249](0249-the-hosts-api-its-items-and-their-table.md)'s table says.

**The run ends with its last window**, the owner's choice: closed by the person or by the
application, after `App::stop`. Every window is equal, the first included. macOS's custom, where a
program stays open without a window, is decided at M6d.7d.

**A termination signal is asked once**, the owner's choice: SIGTERM, SIGINT, SIGHUP, or on Windows
the console's Ctrl+C or Ctrl+Break, asks the application whether the whole program closes, one
answer for all its windows. Allowed, the run ends; kept, every window stays open. A second signal
ends the process at once, as before.

**New notifications show on the active window**, the owner's choice: the target of the last key,
button or focus given. One already shown stays on its window, and moves to the active one if its
window closes.

The lead's, within them:

- **The application's side.** Each call of `App` takes `Windows`, the application's windows, in
  place of `Window`. `Windows::open(settings)` opens a window after the call and answers its target
  at once; a window's target names it, the first `TargetId::MAIN`, each next one a new number,
  never used again. `App::close_requested` is told whether one window or the whole program is
  asked. `App::window_closed` tells the application each window that closes during the run,
  whoever closed it, before its target goes, so that it may keep what its roots hold. A window
  that is opening counts as open. `stop` runs with every window's roots whole: no target goes as
  the run ends.
- **A target removed.** `Ui::remove_target` removes the roots that stand on a target, with their
  layers, and forgets what the interface keeps of it: its input, size, frames and clipboard's reads.
  The interface keeps the numbers of removed targets, and refuses them from then on: an event, a
  size or a time given there changes nothing, and a root added there panics. Once the active target
  is removed, the active one is the last active of those left. The host serves a target's outputs
  before it removes it.
- **The layer.** Windows are named by a `WindowId` that the layer gives. The host asks
  `open(opening)`, which answers at once, and the core calls `Handler::opened` once the platform
  sized the window, at a later turn, never blocking the others on a round trip. `close(id)` is
  applied after the host's call: the core calls `Handler::closing(id)`, then destroys the window, so
  that what the host made on its handles always goes first. A platform whose own loop holds the
  thread (Win32's modal loop, AppKit's) turns the host through the same steps from within its wait.
  Inputs stay one list in their order, each naming its window.
- **One device for every window.** The device holds no window's handles: each window keeps its
  surface and its handles. A device lost drops every surface first, opens a new device for a window
  that lives, and makes each surface again. A window's surface has its own budget; past it, the run
  ends, as before.
- **Pacing.** Each window has its pacing, signal and presentations. One turn runs one step of the
  application, then draws each window whose frame is due, its work counted from its own draw's
  start; a pointer's moves are held by window and pointer. A wake asks a frame only of the windows
  whose targets need one.
- **The trace.** One file; each window's frames on tracks of its own, each event naming its target;
  images keyed by target and number.
- **Wayland.** Each window its surface, toplevel, scale and frame callbacks; the pointer, the
  keyboard and each finger follow the surface that the compositor names. Outputs bound as they
  come and forgotten as they go; one seat at a time, the first the compositor names, another taken
  as it goes or where none was there. The display's period, where the compositor tells none, is the
  current mode's of the output that the presentation names.
- **X11.** Each window its Present's notices, RandR's period and states, on the one connection.

## Alternatives considered

Of the owner's:

- **The first window ends the run, closing the others**: simple for panels around a main window,
  wrong for equal windows, two documents.
- **The application ends the run itself**, as winit: the most supple, but each application writes
  it, and one that forgets lives on without a window.
- **A signal asked window by window**: no new notion, but a question per window, and a signal that
  leaves the program half closed.
- **Notifications on the oldest window still open**: one place, but perhaps behind the window in
  use; **named by the program**: an option that nothing asks for yet.
- **M6d.7e1 whole**, Windows included: one check end to end, but a very long milestone checked on
  Windows by CI alone, each push cancelling the run before.
- **M6d.7e cut in two or with the bar first**, or **a layer's own target built now**: the bar's code
  made again per window; a feature that nothing reads.

Of the lead's:

- **A window opened in one call that waits for the platform's size**: blocks every other window
  on Wayland's round trip, and cannot run from within AppKit's loop.
- **The application removes its roots before a window closes**: roots left on a closed target
  draw nowhere, and every application writes the same code.
- **Targets numbered by uwui**: one way more of naming them; the host numbers its own, uwui refusing
  the removed.
- **A window that its host closes on a failure, the run going on**: past a window's budget the run
  ends, as for one window today; going on is decided when a reader needs it.
- **One thread of the vertical blank per window on Windows**, as today: a wake per window and per
  refresh, ten times the work with ten windows.

## Consequences

- `uwui-windowing`'s and `uwui-desktop`'s APIs change: the examples and the tests move to
  `Windows`. No new dependency.
- uwui gains `Ui::remove_target`; ADR-0256's notifications on `TargetId::MAIN` and ADR-0264's
  records kept for the interface's life no longer hold.
- Until M6d.7e1b, a program on Windows opens one window; `scripts/host-cost.py` reads the first
  window's frames.
- The modal root that blocks another window, and agents' waits on a removed target, stay as
  [`debt.md`](../debt.md) holds them.

## Validation and reconsideration

Read: the sources above, the repository. Reviewed: the design, by a challenge, whose findings
changed it. Tested: at M6d.7e1a, uwui's removal and the core's order on every platform; two windows
in the series of compositors and under Xvfb. Reconsider when macOS's layer comes, whose loop and
custom differ, or when an application needs a window that fails to go on without the run.
