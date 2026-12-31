# X11 and Wayland

## The OpenXterm window

On an X11 desktop the window is an X11 window. On a Wayland desktop that also
runs XWayland, it opens through XWayland by default, because only there can
it accept files dropped from a file manager. **Settings › General › Use
native Wayland** opens it as a native Wayland window
instead (sharper text at fractional scaling, no drag-and-drop uploads); it
takes effect at the next start. `OPENXTERM_BACKEND=x11` or
`OPENXTERM_BACKEND=wayland` overrides the setting for one run.

Settings stays above the main window either way. On X11 and XWayland it is a
window of its own; as a native Wayland window, OpenXterm cannot ask for that,
so Settings opens inside the main window.

Shells started inside OpenXterm keep `WAYLAND_DISPLAY` either way.

## Forwarding remote X11 programs

A session's **X11 forwarding** option runs `ssh` with `-X` (*Untrusted*,
restricted by the X server's security extension) or `-Y` (*Trusted*, full
access to your display). Prefer Untrusted; use Trusted only for a server you
trust with your whole desktop, since a trusted X client can read your
keystrokes and screen.

Forwarding needs a local X server: `DISPLAY` set (on Wayland, XWayland
provides it) and `xauth` installed. **Tools › X11 / Remote GUI** checks both
and says what is missing.
