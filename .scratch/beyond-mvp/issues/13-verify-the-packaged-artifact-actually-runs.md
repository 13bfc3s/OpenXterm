# Verify the packaged artifact actually runs

Status: resolved

Phase: 3 · Priority: P1 · Effort: S

Resolved: `release-artifacts.yml` runs the packaged executable and installs the deb through apt before publishing

## Problem

CI verifies the checksum, the ELF class and the dpkg metadata, and never executes
the packaged binary (`release-artifacts.yml:31-46`, `:57-76`).
`packaging/README.md` tells users to run `openxterm --version` after extracting;
CI never does.

A binary that builds and is correctly shaped but aborts on a missing shared
library would pass every current gate. That is a live risk here: `eframe` pulls
in X11, Wayland and GL loaders, and `packaging/deb/build.sh:47` declares only
`Depends: libc6, openssh-client`. The deb is never installed in CI, so the
dependency list is unvalidated.

## What to do

- Execute the packaged binary in CI — at minimum `--version`, and `--gui-plan`
  or the equivalent headless path if one can run without a display.
- Install the deb in a clean container and run it from the installed path.
- Fix `Depends:` to list the real runtime libraries once the install test shows
  what is missing.

## Done when

- CI fails if the packaged binary cannot start.
- The deb installs and runs in a container that had no build dependencies.

## Comments

- 2026-08-25: Done, and the ticket's premise needed refining. It said a binary
  that "aborts on a missing shared library would pass every current gate". The
  truth is worse.

  `readelf -d` on the release binary shows `DT_NEEDED` is only `libc.so.6`,
  `libgcc_s.so.1`, `libm.so.6` and the loader. **Every GUI library is
  `dlopen`ed** by winit and glutin — `libEGL.so.1`, `libGL.so.1`,
  `libX11.so.6`, `libX11-xcb.so.1`, `libwayland-client.so.0`,
  `libwayland-egl.so.1`, `libxkbcommon.so.0`. So the binary does *not* abort on
  a minimal system: it starts, `--version` succeeds, and the failure lands
  later when a window is opened. Harder to diagnose than an abort, and a
  `--version` smoke test can never catch it.

  Two changes follow from that.

  **Both release jobs now run what they packaged** — extract, then execute
  `--version`. That proves the executable and everything the linker recorded.
  Verified here: the packaged tarball binary prints `OpenXterm 0.1.0`.

  **`Depends:` is now derived, not written.** `packaging/deb/build.sh` reads
  `DT_NEEDED` off the binary, adds a documented list of the dlopened backends
  (they cannot be discovered by running anything), resolves each soname to a
  package with `dpkg-query -S`, and **fails the build** if any cannot be
  resolved rather than guessing a name. It went from

      Depends: libc6, openssh-client

  to

      Depends: libc6, libegl1, libgcc-s1, libgl1, libwayland-client0,
               libwayland-egl1, libx11-6, libx11-xcb1, libxkbcommon0,
               openssh-client

  every name from a real dpkg query. The refusal path was verified too: with
  `libegl1` absent the build stopped with "Cannot resolve a package for:
  libEGL.so.1" rather than shipping a package that cannot run. The deb job
  installs the backends first so resolution succeeds, then installs the built
  package through apt — which is what actually validates the dependency line —
  and runs it.

  Two side effects worth noting. `tests/packaging_deb.rs` asserted
  `Depends: libc6, openssh-client` verbatim, encoding the wrong list; it now
  asserts each required package is present. And the workflow-grepping test in
  `tests/packaging_tarball.rs` failed on a frozen count of cleanup traps
  (`left: 3, right: 2`) when the new extraction was added — exactly the
  brittleness the audit called out. It now asserts the invariant that matters:
  every extraction cleans up after itself.

  **Still not covered:** the GUI actually starting. `--version` does not
  `dlopen` anything, so nothing here proves the declared backends are
  sufficient. That needs a real display — `xvfb-run` plus a launch the app can
  exit from, and there is no flag for that today.
