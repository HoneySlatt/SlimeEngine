# 0325. Several windows on Windows: the run's state apart, a window of messages, a signal per display

- Status: Accepted; supersedes in part
  [0317](0317-m6d7c-cut-in-three-windows-on-windows-sys-its-frames-on-the-displays-vertical-blank-direct3d-12-by-default.md)
  (a signal's thread for each display, not each window),
  [0318](0318-windows-keys-from-their-messages-altgr-neither-control-nor-alt-touch-and-the-pen-through-pointer-messages.md)
  (Space's text after a dead key),
  [0320](0320-m6d7c3-cut-in-three-a-windows-window-held-while-hidden-its-resume-told-at-once-its-sessions-end-never-held-back.md)
  (the cloak's hook, the run's) and
  [0322](0322-a-windows-window-covered-by-others-chromiums-rule-borderless-displays-a-net-while-held.md)
  (one cover's thread for the process)
- Date: 2026-12-13

## Context

[ADR-0324](0324-several-windows-the-run-ends-with-the-last-a-signal-asked-once-targets-removed-m6d7e-cut-in-three.md)
gave M6d.7e1b several windows on Windows. It set the main lines: the layer's state of the run
apart from each window's; the waker's and the deadline's messages on a window of messages alone
that lives for the run; one thread of the vertical blank for each display in use; one cover's
thread for the process, which counts the program's own windows among those that cover, as
[ADR-0322](0322-a-windows-window-covered-by-others-chromiums-rule-borderless-displays-a-net-while-held.md)
said. This ADR records how the layer does it, and the two choices of behaviour that it left open.

The facts, read on 2026-12-13 in the repository:

- `uwui-windowing`'s Win32 layer kept everything in one `State`: the host lent to the procedure,
  the depth of Win32's modal loop, a panic held, the waker's and the deadline's messages, the
  signal's thread, the cover's thread and the cloak's hook.
- Win32's modal loops (a move, a resize, a menu) dispatch the messages posted to any window of the
  thread, and drop those posted to the thread itself.
- The cover's hooks skip the program's own events (`WINEVENT_SKIPOWNPROCESS`). The walk already
  counts every top-level window above the one it follows, the program's own included.
- Where Windows keeps a dead key, for the thread or for the whole desktop, the repository says both
  ways, ADR-0318 the desktop; no test on Windows tells. The layer remembered the dead key that it
  last saw, to give Space after it the dead key's character, and forgot it as the focus went.

A challenge of a first design found the faults that the lead's choices below answer:

- a display's refresh shared by its windows would have woken a hidden or covered window whenever
  another window on that display drew;
- the depth of the modal loop would have stayed raised for good after a window closed within its
  own drag, since Windows sends no `WM_EXITSIZEMOVE` to a window that went;
- the drag test it proposed could pass on the very fault it was meant to catch;
- a window's state could have been freed twice when its creation fails;
- a cover's thread that died behind a lock could have left windows held while seen;
- the program's own windows moved during a drag would have frozen another window;
- a borrow of the run held across a call of Win32 would have panicked in a procedure;
- a dead key would have been lost when the focus moved to another window; and the closing review
  found that keeping it instead was right under one reading of Windows alone.

## Decision

The owner's choices, of 2026-12-13:

- **A new window takes the focus as it opens**, as compositors give it on Linux and as winit and
  GTK do, but not while a move, a resize or a menu of the program's runs, which its activation
  would end. There it shows without taking the focus (`SW_SHOWNA`).
- **A new window opens on the display of the window in use**: a step below and right of the
  window last activated, the step being a title bar's height and a frame's at that window's scale,
  within that display's work area, back at its edge along an axis where it would leave it. The first
  window opens where Windows places it.

The lead's, within them and within ADR-0324:

- **The run and its windows.** A `Run` holds what is the run's: the host lent to the procedures,
  Win32's modal loops, a panic held, the inputs in their order, the keyboard, the threads, the
  session's lock as last told. Each window's state lives in an `Rc`. `WM_NCCREATE` takes a count of
  its own, and `WM_NCDESTROY` gives it back. Each procedure holds a count for the call, so that a
  window closed from within its own drag frees nothing in use. No borrow of the run is held across a
  call of Win32 that may send a message.
- **The modal loops** are a stack of the windows whose loop runs, its length the depth. A window
  that closes leaves the stack, its loop asked to end (`WM_CANCELMODE`, `EndMenu`), then Windows
  destroys it at once.
- **The window of messages** (`HWND_MESSAGE`) is made before the first window and destroyed after
  every thread that posts to it has ended. Every thread posts to it, naming a display or a window by
  its number: a wake, the deadline, a display's refresh, a window's cover. A message naming a window
  that went is dropped, and no thread posts to a window's handle, which Windows may give again to
  another program's window. The waker posts under a lock that the run's end empties. The session's
  end, the displays' changes and the power's notices stay on the real windows, which receive them;
  the session's end is handled once for the run, the others by each window, harmlessly.
- **The signal.** One thread for each display that a window asked a refresh of, started at that
  first ask and kept while the display lives; `WM_DISPLAYCHANGE` ends the threads of displays that
  went, and their windows ask the display that now holds them. Each thread counts its refreshes. A
  window keeps the count read at its ask, and is given the first refresh counted past it. A window
  whose signal is held, hidden or covered, asks no refresh and is given none; one that hides while
  it waits for a refresh holds that ask instead.
- **The cover.** One thread for the process, a watch for each window, the windows' order read once
  for all the walks that are due. It shares with the windows a table under a lock, held only to copy
  or change a few values; a lock left by a panic is taken as it is. As the thread ends, a panic
  included, every window is seen. Each window's procedure tells the thread its own changes, which
  count for the other windows as the WinEvents that they stand for: raised, shown, hidden,
  minimized, restored, moved (during a drag too), a drag begun and ended, cloaked, destroyed. The
  queue of those events is bounded, and an overflow counts as a change.
- **The cloak's hook** is the run's, one for the process's windows.
- **The keyboard** is the thread's, one for every window, each event told to the window that holds
  the focus. **Space's text after a dead key**, superseding ADR-0318's dead key of the layer's own:
  the layer keeps no dead key; Space's text is its own characters, which Windows gives, a dead
  key's after one, which Windows types alone, else a space. It is right wherever Windows keeps a
  dead key, in another window of the program or after another program spent it.

## Alternatives considered

Of the owner's:

- **A new window always takes the focus**: simpler, but it would end a drag or a menu in progress.
- **A new window never takes the focus unless the application asks**: not what the compositors
  do on Linux.
- **Windows' own place for a new window** (`CW_USEDEFAULT`): no code, but perhaps on the primary
  display while the program is on another; to be checked by hand.

Of the lead's:

- **Thread messages** for the wake and the deadline: Win32's modal loops drop them.
- **Threads that post to each window's handle**: a handle reused by another program's window
  would receive the layer's messages.
- **A window destroyed later, outside the modal loop**: a hidden window kept alive and its
  messages to ignore; the `Rc` held for each call makes destroying at once safe.
- **One signal's thread per window**, as before: rejected by ADR-0324.
- **Each display's thread stopped once no window lies on it**: a window dragged along two
  displays' edge would start and stop threads at each present; a parked thread costs nothing.
- **A keyboard for each window**: Windows' focus and keys are the thread's.
- **A dead key kept by the layer across the focus**: wrong where Windows keeps it for the desktop
  and another program spends it.

## Consequences

- `uwui-windowing`'s Win32 layer splits into `mod.rs`, the run, and `window.rs`, each window; the
  signal's and the cover's threads serve every window. No API changes; no new dependency.
- A program on Windows opens several windows. `uwui-desktop`'s Windows test checks them: two
  windows that draw while one is dragged, a wake and Ctrl+Break once the first closed, each window
  held while covered, by another program's window or by its own.
- What is left is in [`debt.md`](../debt.md): one deadline for the run, which keeps the cover's
  watch of a window that rests while another window's timer comes soon; several displays, their
  rates and scales, checked by hand.

## Validation and reconsideration

Read: the repository; Win32's behaviour from Microsoft's documentation as known, not read on the
web this time. Reviewed: the design, by a challenge, whose findings changed it; the milestone, by a closing
review, whose findings changed the dead key's rule and the tests. Tested: the
layer's run, modal stack, refresh's dispatch and a later window's place by unit tests on Windows;
Space's text after a dead key on every platform; the tests above on CI's Windows runner. Reconsider
when a display's refresh needs a window of its own, as with DXGI's statistics at M6d.7c3b, or when
an application asks to place its windows itself.
