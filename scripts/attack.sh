#!/usr/bin/env bash
# Runs every attack again and again with new seeds, until the time is up or something breaks.
#
# Usage: scripts/attack.sh <first seed> <minutes>

set -euo pipefail
cd "$(dirname "$0")/.."

first=${1:?give the first seed}
minutes=${2:?give the number of minutes}
[[ $first =~ ^[0-9]+$ && $minutes =~ ^[0-9]+$ ]] || { echo "both must be whole numbers" >&2; exit 2; }

# Each round moves every test's seeds by this much, which is more than any test uses.
step=10000

# Full speed, and still with every overflow check and debug assertion.
export CARGO_PROFILE_TEST_OPT_LEVEL=3
attack=(cargo test --quiet --locked -p faultline-storage -p faultline-raft -p faultline-kv
  --test crashes --test cluster --test database)
"${attack[@]}" --no-run

log=$(mktemp)
trap 'rm -f "$log"' EXIT
rounds=0
SECONDS=0
while ((SECONDS < minutes * 60)); do
  offset=$((first + rounds * step))
  if ! FAULTLINE_SEED_OFFSET=$offset "${attack[@]}" -- >"$log" 2>&1; then
    cat "$log"
    {
      echo "## Something broke in round $((rounds + 1))"
      echo
      echo '```text'
      grep -E 'seed [0-9]+|only [0-9]+' "$log" || tail -n 20 "$log"
      # If the failure was made small, also the steps that cause it.
      sed -n '/^steps that are needed/,/^$/p' "$log"
      echo '```'
      echo
      echo "To see it again, on the same version of the code:"
      echo
      echo '```bash'
      echo "FAULTLINE_SEED_OFFSET=$offset cargo test --workspace"
      echo '```'
    } | tee -a "${GITHUB_STEP_SUMMARY:-/dev/null}"
    exit 1
  fi
  rounds=$((rounds + 1))
done

echo "Nothing broke in $rounds rounds, with seeds from $first up." | tee -a "${GITHUB_STEP_SUMMARY:-/dev/null}"
