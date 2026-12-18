# winit panics when the X11 window is destroyed under it

Status: wontfix

Not ours to fix in code, and not being filed upstream either. Reaching it takes
a deliberate destroy, and autosave already caps what that costs to a couple of
seconds of arrangement — which is less than the bug is worth chasing through
someone else's release cycle.

Kept because the diagnosis is the expensive part: the next person to see this
backtrace should not re-derive it, and anyone who does decide to file it
upstream has everything they need below.

## What happens

Destroy the app's X11 window without its cooperation — `xkill`, a call to
`XDestroyWindow`, `xdotool windowclose` (libxdo carries no `WM_DELETE_WINDOW`
string; it destroys the window outright) — and the process dies with:

```
thread 'main' panicked at winit-0.29.15/src/platform_impl/linux/x11/window.rs:1316:14:
called `Result::unwrap()` on an `Err` value: X11(X11Error {
    error_kind: Drawable, error_code: 9, sequence: 51961,
    bad_value: 2097155, minor_opcode: 0, major_opcode: 14,
    request_name: Some("GetGeometry") })
```

Normal closing is unaffected: a window manager sends `WM_DELETE_WINDOW`, winit
raises `CloseRequested`, and eframe exits cleanly. That is also the path
OpenXterm's own **Quit** uses.

## Why

`inner_size_physical` unwraps behind an assumption that is not true:

```rust
pub(crate) fn inner_size_physical(&self) -> (u32, u32) {
    // This should be okay to unwrap since the only error XGetGeometry can return
    // is BadWindow, and if the window handle is bad we have bigger problems.
    self.xconn
        .get_geometry(self.xwindow)
        .map(|geo| (geo.width.into(), geo.height.into()))
        .unwrap()
}
```

`GetGeometry` takes a **DRAWABLE**, not a WINDOW, so the server answers a
destroyed one with `BadDrawable` (9), not `BadWindow` (3). The comment names
the one error it did not get.

**winit 0.30.13 has the identical function, the identical comment and the
identical unwrap** (`window.rs:1242`), so upgrading eframe does not help. Any
X11 winit application is exposed.

## Suggested upstream fix

Return the last known size instead of unwrapping — `shared_state_lock()`
already carries enough to answer, and a window that is gone has no geometry
worth panicking over:

```rust
self.xconn
    .get_geometry(self.xwindow)
    .map(|geo| (geo.width.into(), geo.height.into()))
    .unwrap_or_else(|_| self.shared_state_lock().last_inner_size)
```

At minimum the comment should stop asserting something false.

## Why we did not patch it here

The only in-repo fix is `[patch.crates-io]` against a vendored winit — 58k
lines and 2.5 MB committed, re-patched on every upgrade — for a two-line change
that belongs upstream. Put to the maintainer, who chose not to.

What we did instead is remove the *cost*: the workspace is written as it
changes rather than only in `on_exit`, so a forced destroy now costs at most a
couple of seconds of arrangement rather than the whole saved layout. That was
worth more than the one crash anyway, because `kill -9`, OOM kills, driver
faults and power loss all had the same cost and none of them had a fix.

See `controllers/workspace_autosave.rs`.
