#!/usr/bin/env bash
set -euo pipefail
pin=${1:-.config/mise/conf.d/chrono-harness.toml}
if [[ $# == 0 ]]; then
  release=$(mise which chrono-pr)
else
  release=${2:?provide the installed component executable}
fi
case "$RUNNER_OS/$RUNNER_ARCH" in
  Linux/X64) platform=linux-x64 ;;
  macOS/ARM64) platform=macos-arm64 ;;
  *) printf 'Unsupported chrono-pr platform %s/%s\n' "$RUNNER_OS" "$RUNNER_ARCH" >&2; exit 1 ;;
esac
tool='tools."http:chrono-pr"'
version=$(mise config get --file "$pin" "$tool.version")
checksum=$(mise config get --file "$pin" "$tool.platforms.$platform.checksum")
digest=$(shasum -a 256 < "$release")
actual="sha256:${digest%% *}"
if [[ "$actual" != "$checksum" ]]; then
  printf 'chrono-pr %s for %s has %s, expected %s\n' "$version" "$platform" "$actual" "$checksum" >&2
  exit 1
fi

test "$(git rev-parse HEAD)" = "$GITHUB_SHA"
landed_commit=$GITHUB_SHA
if [[ "$GITHUB_EVENT_NAME" == pull_request ]]; then
  pr_identity=$(jq -er '[.number, .pull_request.head.sha] | @tsv' "$GITHUB_EVENT_PATH")
  read -r pr_number pr_head <<< "$pr_identity"
  landed_commit=$(git rev-parse HEAD^1)
  test "$(git rev-parse HEAD^2)" = "$pr_head"
  printf 'Verified candidate %s for PR #%s at head %s\n' "$GITHUB_SHA" "$pr_number" "$pr_head"
fi
printf 'Verified chrono-pr v%s for %s at %s with %s\n' "$version" "$platform" "$GITHUB_SHA" "$actual"
"$release" pr-reminders | jq -e '.schema == "chrono-pr-reminders/v1" and (.pull_requests | type == "array")'
# Read the actual landed PR when it produced this dev commit. An open PR uses
# its landed base for the same smoke check and never waits on its own checks.
merged=$(gh api "repos/$GITHUB_REPOSITORY/commits/$landed_commit/pulls" |
  jq -r --arg commit "$landed_commit" '
    first(.[] | select(.base.ref == "dev" and .merge_commit_sha == $commit and .merged_at != null))
    | [.number,.head.sha,.merge_commit_sha] | @tsv')
if [[ -z "$merged" ]]; then
  merged=$(gh api --method GET "repos/$GITHUB_REPOSITORY/pulls" \
    -f state=closed -f base=dev -f sort=updated -f direction=desc -F per_page=100 \
    --jq '[.[] | select(.merged_at != null)][0] | [.number,.head.sha,.merge_commit_sha] | @tsv')
fi
read -r number expected landed <<< "$merged"
test -n "$number" && test -n "$expected" && test -n "$landed"
printf 'Reading PR #%s at %s (merge %s)\n' "$number" "$expected" "$landed"
result=$("$release" pr-status --pr "$number" --head-sha "$expected") || {
  rc=$?
  jq '{pr, pr_state, expected_head, observed_head, merge_commit, outcome, error, checks}' <<< "$result" >&2
  # The result includes the original GraphQL stdout even when check reduction fails.
  python3 -c '
import json, sys
for receipt in json.load(sys.stdin)["receipts"]:
    try:
        reply = json.loads(bytes(receipt["stdout_bytes"]))
    except (ValueError, UnicodeError):
        continue
    print(json.dumps(reply, ensure_ascii=True, separators=(",", ":")))
' <<< "$result" | jq -c '
    .data.repository.object as $commit
    | select($commit != null)
    | {oid: $commit.oid, contexts: [
        $commit.statusCheckRollup.contexts.nodes[]?
        | {type: .__typename, name: (.name // .context), state: (.status // .state),
           conclusion, id: .databaseId, suite: .checkSuite.databaseId,
           workflow: .checkSuite.workflowRun.workflow.databaseId,
           latest: [.checkSuite.checkRuns.nodes[]?.databaseId]}
      ]}' >&2 || true
  exit "$rc"
}
jq -e --arg expected "$expected" --arg landed "$landed" --argjson number "$number" \
  '.schema == "chrono-pr-result/v3" and .pr == $number and .pr_state == "MERGED"
   and .observed_head == $expected and .merge_commit == $landed and .command_exit_code == 0' <<< "$result"

# An agent watching an older head must stop as soon as the original PR reports a different head.
case "$expected" in
  0*) other="1${expected:1}" ;;
  *) other="0${expected:1}" ;;
esac
watch_exit=0
watch_result=$("$release" pr-watch --pr "$number" --head-sha "$other" </dev/null) || watch_exit=$?
test "$watch_exit" -eq 4
jq -e --arg expected "$other" --arg observed "$expected" --argjson number "$number" '
  .pr == $number and .expected_head == $expected and .observed_head == $observed
  and .outcome == "stale" and .command_exit_code == 4' <<< "$watch_result"

# Exercise the installed client on a disposable checkout-local reminder database.
fixture=$(mktemp -d)
cleanup_fixture() {
  if [[ -f "$database" ]]; then unlink "$database"; fi
  rmdir "$fixture/.chrono-harness" "$fixture"
}
mkdir -p "$fixture/.chrono-harness"
database="$fixture/.chrono-harness/pr-reminders.sqlite3"
trap cleanup_fixture EXIT
sqlite3 "$database" <<'SQL'
CREATE TABLE reminder(
  repository TEXT NOT NULL, number INTEGER NOT NULL, head TEXT NOT NULL,
  expires INTEGER NOT NULL, PRIMARY KEY(repository,number)
) WITHOUT ROWID;
INSERT INTO reminder VALUES ('example/host', 1, 'expired', unixepoch() - 1);
INSERT INTO reminder VALUES ('example/host', 2, 'boundary', unixepoch());
INSERT INTO reminder VALUES ('example/host', 3, 'live', unixepoch() + 86400);
SQL
"$release" pr-reminders --host-root "$fixture" | jq -e '[.pull_requests[].pr] == [3]'
test "$(sqlite3 "$database" 'SELECT group_concat(number) FROM reminder')" = 3

# Read completed runs so neither platform waits for its own adoption job.
verify_run() {
  local event=$1 filter=$2 run run_number run_head
  run=$(gh api --method GET "repos/$GITHUB_REPOSITORY/actions/workflows/chrono-ci.yml/runs" \
    -f event="$event" -f "$filter" -f status=success -F per_page=1 \
    --jq '.workflow_runs[0] | [.id,.head_sha] | @tsv')
  read -r run_number run_head <<< "$run"
  test -n "$run_number" && test -n "$run_head"
  printf 'Reading %s run %s at %s\n' "$event" "$run_number" "$run_head"
  "$release" run-watch --run "$run_number" --head-sha "$run_head" </dev/null |
    jq -e --arg event "$event" --arg sha "$run_head" --argjson id "$run_number" '
      .schema == "chrono-run-result/v1" and .outcome == "passed" and
      .run.databaseId == $id and .run.headSha == $sha and .run.event == $event and
      .run.status == "completed" and .run.conclusion == "success" and (.run.jobs | length > 0)'
}

verify_run push branch=dev
verify_run pull_request "head_sha=$expected"
