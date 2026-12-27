# What was changed in winit 0.31.0-beta.5

Search for `(patched)`.

- **winit-wayland**: a pen's first side button is `Barrel` and no longer counts as touching the tablet; the
  second is `Other(2)`. The pen has a visible cursor that follows `set_cursor` and `set_cursor_visible`, and can
  drag and resize the window.
- **winit-x11**: pens are reported as tablet tools with pressure. They were dropped before.
- **winit-win32**: each report between two frames carries its own pressure instead of the newest one.
