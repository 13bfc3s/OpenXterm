# Escape glob characters in sftp batch paths

Status: resolved

Phase: 5 · Priority: P1 · Effort: S · Triaged from the deferred backlog, 2026-12-17

## Problem

`sftp_batch_quote` (`src/sftp.rs`) wraps a path in double quotes and escapes
only `\` and `"`. OpenSSH's sftp still glob-expands quoted arguments for
`get`, `put`, `rm`, `ls` and `chmod`, so `*`, `?` and `[` in a filename are
patterns: `report[1].txt` matches `report1.txt`, not itself, and a name with
`*` can match other files. The worst case is `rm` on a name containing `*`.

## What to do

- Confirm against real OpenSSH first, with the Live SSH harness
  (`tests/` + the disposable sshd): create `a[1].txt` and `a1.txt`, delete
  `a[1].txt` through the batch path, and check which file went.
- Backslash-escape `*`, `?`, `[` and `]` in arguments of globbing commands,
  inside the quotes, as sftp's `makeargv` keeps escapes for `glob`.
- Unit tests for the quoting; a live test for the delete case.

## Done when

- Download, upload, rename and delete work on names containing `*`, `?`, `[`
  and `]`, and never touch another file. The live test proves the delete case.

## Resolution

2026-12-17: **not a bug; now guarded by a live test.** OpenSSH's sftp escapes
`*`, `?` and `[` itself when they appear inside double quotes (`makeargv`), and
`sftp_batch_quote` quotes every value holding anything but
`[A-Za-z0-9/._\-@:+]`, so a name with a glob character always reaches sftp
quoted and is taken literally. `tests/live_ssh.rs`,
`sftp_treats_glob_characters_in_names_literally`, proves it against the
disposable sshd: it uploads `a[1].txt`, `a1.txt`, `star*.txt`, `star1.txt`,
`what?.txt` and `whatx.txt`, downloads `star*.txt`, deletes the three glob-named
files, and checks the other three are untouched. It passes. The August audit
read the quoting function without the sftp side.
