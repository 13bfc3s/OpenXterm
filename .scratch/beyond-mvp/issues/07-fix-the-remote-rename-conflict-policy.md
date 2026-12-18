# Fix the remote rename conflict policy

Status: resolved

Phase: 1 · Priority: P0 · Effort: S

Resolved: CHANGELOG, "Renaming a remote file no longer overwrites an existing one" - issued as `rename -l`

## Problem

Remote rename fails every time. `sftp_prompt_operation` sets
`draft.conflict_policy = ConflictPolicy::FailIfExists` for
`SftpPromptAction::Rename` (`src/native_window.rs:665-673`). That draft flows
through `build_sftp_operation` (`:1015-1019`) into
`FileOperationPlan::rename(from, to, policy)` verbatim — no policy rewrite, no
pre-existence check anywhere.

`to_sftp_batch_command` then refuses any rename policy except `Overwrite`,
returning `Err("sftp batch mode cannot safely enforce this rename conflict
policy")` (`src/sftp.rs:859-872`).

The plan builds cleanly, so nothing fails until the worker runs the batch — the
error surfaces as a late failure rather than a rejected action.

Smallest fix in Phase 1.

## What to do

Pick one:

- **Check first.** Stat the destination over SFTP before building the plan and
  reject the rename in the prompt if it exists, then emit the plan with
  `Overwrite`. Honest about the policy and gives the user the error immediately;
  costs a round trip and has a TOCTOU window.
- **Use `-f`-style refusal.** If sftp batch can express a non-clobbering rename
  in the target OpenSSH versions, emit that and drop the restriction in
  `to_sftp_batch_command`. Verify against real sftp before committing to this.

Recommend the first. The TOCTOU window on an interactive rename is acceptable
and the immediate error is a real UX gain.

## Done when

- Renaming a remote file to a free name succeeds.
- Renaming onto an existing name is refused, with the refusal visible at the
  prompt rather than after the batch runs.
- A test covers both, so the policy mismatch cannot silently return.
