# The listing parser mangles some names and fails a whole directory on one bad line

Status: resolved

Phase: 5 · Priority: P1 · Effort: S · Triaged from the deferred backlog, 2026-12-17

## Problem

`parse_sftp_long_listing_in` (`src/sftp.rs`) splits each line on whitespace and
rejoins the name with single spaces:

- A file named `two  spaces.txt` (two spaces) is listed as `two spaces.txt`.
  Every action on it (download, rename, delete, edit) then names a file that
  does not exist. Leading and trailing spaces and tabs in names are lost the
  same way. Confirmed 2026-12-17 by feeding the parser such a line.
- One line it cannot parse returns `Err` for the whole directory, so the user
  sees an error instead of the other entries. Confirmed with a single
  `garbage line` after a valid entry.

## What to do

- Take the name as the rest of the line after the eighth field, by position,
  not by re-joining split fields. Keep the ` -> ` symlink split.
- Skip a line that does not parse, and report how many were skipped (a notice
  or a log line), instead of failing the listing.
- Tests in `tests/` for both, beside the existing listing tests.

## Done when

- `two  spaces.txt` round-trips through a listing unchanged.
- A listing with one malformed line yields every other entry.

## Resolution

2026-12-17. `listing_columns` takes the eight leading columns and the rest of
the line verbatim, so names keep repeated, leading and trailing spaces (and so
do symlink targets). A line that does not parse, or whose size or mode does
not, is skipped and logged with the directory and a count. Output with nothing
readable at all is still an error, since an empty folder lists `.` and `..`.
Tests: the three `listing_*` tests at the end of `tests/sftp.rs`.
