#!/usr/bin/env bash
set -euo pipefail

results_dir="$RUNNER_TEMP/historical-verification"
results="$results_dir/results.tsv"
input_errors="$results_dir/input-errors.log"
summary="${GITHUB_STEP_SUMMARY:-$results_dir/summary.md}"
mkdir -p "$results_dir"
printf 'pr\tsha\tfetch\tdocs\tfmt\tclippy\tbuild\ttest\toverall\n' > "$results"
: > "$input_errors"

write_summary() {
  local fragment="$results_dir/summary-fragment.md"
  {
    echo "## Historical PR verification — shard ${SHARD_INDEX:-?}/${SHARD_COUNT:-?}"
    echo
    echo '> Exact-head tests skip the expensive Debian package-construction test; current main and applicable open PR heads are covered by the Release artifacts workflow.'
    if [[ -s "$input_errors" ]]; then
      echo
      echo "**Input validation failed. No historical code was executed.** See the uploaded input-errors log."
    fi
    echo
    echo '| PR | SHA | Fetch | Docs | Format | Clippy | Build | Test | Overall |'
    echo '|---:|:----|:-----:|:----:|:------:|:------:|:-----:|:----:|:-------:|'
    tail -n +2 "$results" | while IFS=$'\t' read -r pr sha fetch docs fmt clippy build test overall; do
      printf '| #%s | `%s` | %s | %s | %s | %s | %s | %s | **%s** |\n' \
        "$pr" "$sha" "$fetch" "$docs" "$fmt" "$clippy" "$build" "$test" "$overall"
    done
  } > "$fragment"
  cat "$fragment" >> "$summary"
}

finish() {
  local rc=$? summary_rc
  trap - EXIT
  set +e
  (set -e; write_summary)
  summary_rc=$?
  ((summary_rc == 0)) || rc=1
  exit "$rc"
}
trap finish EXIT

mapfile -t raw_targets < <(printf '%s\n' "$HISTORICAL_TARGETS" | sed '/^[[:space:]]*$/d')
if ((${#raw_targets[@]} != 77)); then
  printf 'Expected exactly 77 targets, received %d\n' \
    "${#raw_targets[@]}" >> "$input_errors"
fi
if [[ ! "${SHARD_INDEX:-}" =~ ^[0-9]+$ || "${SHARD_COUNT:-}" != 7 ]] \
  || ((10#${SHARD_INDEX:-0} >= 7)); then
  echo "Invalid shard configuration" >> "$input_errors"
fi

declare -A seen_pr=() seen_sha=()
targets=()
for index in "${!raw_targets[@]}"; do
  target="${raw_targets[index]}"
  if [[ ! "$target" =~ ^([1-9][0-9]{0,9})=([0-9a-f]{40})$ ]]; then
    printf 'Line %d is not PR=40-character-lowercase-SHA\n' "$((index + 1))" >> "$input_errors"
    continue
  fi
  pr="${BASH_REMATCH[1]}"
  sha="${BASH_REMATCH[2]}"
  if ((10#$pr > 2147483647)); then
    printf 'Line %d PR number exceeds GitHub numeric range\n' \
      "$((index + 1))" >> "$input_errors"
    continue
  fi
  if [[ -n "${seen_pr[$pr]:-}" || -n "${seen_sha[$sha]:-}" ]]; then
    printf 'Line %d duplicates a PR or SHA\n' "$((index + 1))" >> "$input_errors"
    continue
  fi
  seen_pr[$pr]=1
  seen_sha[$sha]=1
  targets+=("$pr=$sha")
done
if [[ -s "$input_errors" ]]; then
  cat "$input_errors" >&2
  exit 2
fi

shard_targets=()
for index in "${!targets[@]}"; do
  if ((index % SHARD_COUNT == SHARD_INDEX)); then
    shard_targets+=("${targets[index]}")
  fi
done

run_check() {
  local pr="$1" name="$2" limit="$3"
  shift 3
  local log="$results_dir/PR-${pr}-${name}.log" rc status
  echo "::group::PR #${pr}: ${name}" >&2
  if timeout --foreground --signal=TERM --kill-after=10s "$limit" "$@" >"$log" 2>&1; then
    rc=0
  else
    rc=$?
  fi
  if ((rc == 0)); then
    status=pass
  else
    tail -n 40 "$log" >&2 || true
    if ((rc == 124 || rc == 137)); then
      status=timeout
    else
      status=fail
    fi
  fi
  if ! printf '\nexit_code=%d\n' "$rc" >> "$log"; then
    echo "::endgroup::" >&2
    return 1
  fi
  echo "::endgroup::" >&2
  printf '%s' "$status"
}

declare -A fetched=()

record_assigned_failure() {
  local target pr sha
  for target in "${shard_targets[@]}"; do
    pr="${target%%=*}"
    sha="${target#*=}"
    printf '%s\t%s\t%s\tskip\tskip\tskip\tskip\tskip\tfail\n' \
      "$pr" "$sha" "${fetched[$pr]:-fail}" >> "$results"
  done
}

# Install a short-lived fetch credential only after all input has validated.
# The token is removed from this process immediately and from Git config before
# any historical build script, proc macro, binary, or test executes.
credential_log="$results_dir/credential-scrub.log"
if [[ -z "${PREFETCH_TOKEN:-}" ]]; then
  echo 'Missing prefetch credential; refusing to execute historical code.' > "$credential_log"
  record_assigned_failure
  exit 1
fi
if ! prefetch_auth=$(printf 'x-access-token:%s' "$PREFETCH_TOKEN" | base64 -w0); then
  unset PREFETCH_TOKEN
  echo 'Could not encode prefetch credential; refusing historical execution.' > "$credential_log"
  record_assigned_failure
  exit 1
fi
unset PREFETCH_TOKEN
if ! git config --local http.https://github.com/.extraheader \
    "AUTHORIZATION: basic $prefetch_auth"; then
  unset prefetch_auth
  echo 'Could not install prefetch credential; refusing historical execution.' > "$credential_log"
  record_assigned_failure
  exit 1
fi
unset prefetch_auth

# Fetch and validate every assigned immutable pull ref before historical code runs.
for target in "${shard_targets[@]}"; do
  pr="${target%%=*}"
  sha="${target#*=}"
  pr_dir="$results_dir/PR-${pr}"
  fetch_log="$pr_dir/fetch.log"
  mkdir -p "$pr_dir"
  fetched[$pr]=fail
  if timeout --foreground --signal=TERM --kill-after=10s 1m \
      git fetch --force --no-tags origin "+refs/pull/${pr}/head:refs/remotes/pull/${pr}/head" \
      >"$fetch_log" 2>&1 \
    && [[ "$(git rev-parse "refs/remotes/pull/${pr}/head")" == "$sha" ]]; then
    fetched[$pr]=pass
  else
    tail -n 40 "$fetch_log" >&2 || true
  fi
done

# Remove the short-lived fetch credential before historical execution. Both
# removal and inspection fail closed: 1 means no matching key; every other
# inspection status is unsafe.
if ! git config --local --unset-all http.https://github.com/.extraheader \
    2>"$credential_log"; then
  echo 'Could not remove prefetch credential; refusing historical execution.' \
    >> "$credential_log"
  record_assigned_failure
  exit 1
fi
if git config --local --get-regexp '^http\..*\.extraheader$' \
    >/dev/null 2>"$credential_log"; then
  inspect_status=0
else
  inspect_status=$?
fi
if ((inspect_status != 1)); then
  if ((inspect_status == 0)); then
    echo 'Prefetch credential remained after scrub; refusing historical execution.' \
      >> "$credential_log"
    echo 'Prefetch credential remained after scrub; refusing historical execution.' >&2
  else
    printf 'Credential scrub inspection failed with status %d; refusing historical execution.\n' \
      "$inspect_status" >> "$credential_log"
  fi
  record_assigned_failure
  exit 1
fi

failed=0
for target in "${shard_targets[@]}"; do
  pr="${target%%=*}"
  sha="${target#*=}"
  fetch="${fetched[$pr]}" docs=skip fmt=skip clippy=skip build=skip test=skip overall=fail
  checkout_log="$results_dir/PR-${pr}/checkout.log"

  if [[ "$fetch" == pass ]] \
    && timeout --foreground --signal=TERM --kill-after=10s 1m \
      git checkout --detach --force "$sha" >"$checkout_log" 2>&1 \
    && timeout --foreground --signal=TERM --kill-after=10s 1m \
      git clean -ffdqx >>"$checkout_log" 2>&1; then
    docs=$(run_check "$pr" docs 1m bash -c '
      test -s README.md && test -s CONTRIBUTING.md && test -s SECURITY.md &&
      test -s CODE_OF_CONDUCT.md && test -s CHANGELOG.md && test -d docs || exit 1
      git grep -q "TODO: document" -- README.md docs CONTRIBUTING.md
      rc=$?
      ((rc == 1))
    ')
    fmt=$(run_check "$pr" fmt 2m cargo fmt --all -- --check)
    clippy=$(run_check "$pr" clippy 8m cargo clippy --locked --all-targets -- -D warnings)
    build=$(run_check "$pr" build 8m cargo build --locked)
    test=$(run_check "$pr" test 5m cargo test --locked -- \
      --skip deb_packaging_script_creates_installable_package)
    if [[ "$docs $fmt $clippy $build $test" == "pass pass pass pass pass" ]]; then
      overall=pass
    fi
  else
    fetch=fail
    tail -n 40 "$checkout_log" >&2 2>/dev/null || true
  fi

  [[ "$overall" == pass ]] || failed=1
  printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n' \
    "$pr" "$sha" "$fetch" "$docs" "$fmt" "$clippy" "$build" "$test" "$overall" >> "$results"
done

recorded=0
exec 3< "$results"
IFS= read -r header <&3
[[ "$header" == $'pr\tsha\tfetch\tdocs\tfmt\tclippy\tbuild\ttest\toverall' ]]
while IFS=$'\t' read -r row_pr row_sha row_fetch row_docs row_fmt row_clippy row_build row_test row_overall extra <&3; do
  expected_target="${shard_targets[recorded]}"
  expected_pr="${expected_target%%=*}"
  expected_sha="${expected_target#*=}"
  [[ "$row_pr" == "$expected_pr" && "$row_sha" == "$expected_sha" && -z "$extra" ]]
  [[ "$row_fetch" =~ ^(pass|fail)$ ]]
  [[ "$row_docs $row_fmt $row_clippy $row_build $row_test" \
    =~ ^(pass|fail|skip|timeout)(\ (pass|fail|skip|timeout)){4}$ ]]
  [[ "$row_overall" =~ ^(pass|fail)$ ]]
  ((recorded += 1))
done
exec 3<&-
if ((recorded != ${#shard_targets[@]})); then
  printf 'Result row count mismatch: expected %d, recorded %d\n' \
    "${#shard_targets[@]}" "$recorded" >&2
  exit 1
fi

exit "$failed"
