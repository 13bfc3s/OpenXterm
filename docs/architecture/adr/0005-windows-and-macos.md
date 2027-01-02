# ADR 0005: Windows and macOS

Status: Accepted

Date: 2027-01-01

## Context

OpenXterm was written for Linux and would not compile elsewhere. About fifteen
files used `/proc`, D-Bus, X11, systemd or Unix file permissions directly. The
parts that make up most of the program are not tied to a system: the terminal,
the session store, SSH and SFTP through OpenSSH's own programs (which Windows
and macOS have as well), FTP, and the whole `egui` window.

No Windows or macOS computer is at hand to develop on. What the source does
there is known from GitHub's own machines.

## Decision

1. **One source, no forks.** Linux stays the system OpenXterm is released for
   until the gaps below are closed. Nothing changes for it.
2. **A module that cannot work elsewhere has a second file, with the same public
   functions.** `src/lib.rs` picks it with `#[cfg_attr(…, path = "…")]`, so no
   caller knows. `src/elsewhere/` holds those for every system but Linux, and
   `src/windows/` those for Windows, where macOS shares the Unix one. A stand-in
   does nothing, or says that the feature is not there yet.
3. **Where only a few lines differ, `#[cfg]` stays inside the function.** Two
   copies of a module that is nearly the same would drift apart.
4. **Folders are chosen in one place**, `controllers::user_folders`, and local
   time is read in one place, `local_time`.
5. **A feature that is missing is said to be missing.** Its switch is off and
   says why, rather than being there and doing nothing.
6. **Passwords go to the system's own store**: Credential Manager on Windows, the
   Keychain on macOS. Never to a file of our own.
7. **`.github/workflows/other-systems.yml` builds and tests on both** for every
   pull request. A test that is about Linux says so with `#![cfg(…)]`.

## What works, and what does not yet

Checked by the tests on both: terminals with the system's own shell, sessions,
settings, file listings, the OpenSSH commands that transfers are made of,
passwords in the system's store. On macOS also shells that outlive the window.

Seen once, on 2027-01-01, and not repeated by the tests:

- macOS (GitHub's machine): the window opened and a local terminal worked.
- Windows (GitHub's machine): **no window opened**, because that machine has no
  graphics driver and OpenXterm needs OpenGL 2. Under Wine on Linux the window
  did open. Nobody has seen it on a real Windows computer yet.

| Missing | Windows | macOS |
| --- | --- | --- |
| A window where there is no graphics driver, as in many virtual machines | yes | not met |
| An installer, signing, updates from within the app | yes | yes |
| A file picker for uploads and downloads (drag and drop works) | yes | yes |
| This computer's numbers in the status bar (a server's are there) | yes | yes |
| How far a single upload is | yes | yes |
| Tool windows that stay above the main one | yes | yes |
| One login for all tabs to a server: each asks on its own | yes, OpenSSH cannot there | yes, the socket's path is too long |
| Ending tunnels when OpenXterm crashes | yes | yes |
| Shells that outlive the window | yes | works |

## Order of work

1. This step: it builds, its tests pass, and both stay that way.
2. Windows: a window without a graphics driver, for instance by drawing through
   Direct3D (`wgpu`) there, and a first try on a real Windows computer.
3. File pickers and ending tunnels with the app, on both.
4. Windows: shells that outlive the window, with a process that holds the
   pseudoconsole and serves it over a named pipe.
5. macOS: a short folder for the shared connections.
6. An installer and updates for each. Windows warns about programs that are not
   signed and macOS refuses them, and both certificates cost money every year, so
   whether to buy them is decided then.

Only after step 6 are they called supported.

## Consequences

- A change that uses something only Linux has fails a check on the pull request,
  instead of being found when someone tries to build it.
- Each pull request takes two more jobs. They run beside the others.
- Private files on Windows rely on the user's profile folder, which other users
  cannot read. There is no owner-only mode to set or check as there is on Linux.
- Nobody uses these builds yet. The tests do not show what a window feels like,
  so a person has to try each system before it is released.
