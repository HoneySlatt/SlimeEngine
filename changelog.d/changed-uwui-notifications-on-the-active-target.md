- uwui's notifications show on the active target, the window that the person used last, each
  target a stack of its own, rather than on `TargetId::MAIN`
  (ADR-0324).
- `uwui-desktop`'s `App` takes `Windows` in place of `Window` in each call, and `close_requested`
  is told what is asked (`Asked`); the host's trace names each window's target in its events.
