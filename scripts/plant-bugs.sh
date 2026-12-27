#!/usr/bin/env bash
# Plants known bugs one at a time, and shows which of them the tests catch.
#
# Usage: scripts/plant-bugs.sh [patch...]     (all of bugs/ if none are given)
#
# Works in temporary copies, so the project itself is never changed. Set JOBS to change how many run at
# the same time. Ends with 0 if every bug was caught, 1 if one got away, and 2 if the score means nothing.

# The web crate is left out. It compares whole runs with a saved fingerprint, so it would fail for any change
# at all, and "catch" every bug without showing that a test understands it.

set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
jobs=${JOBS:-3}
# Longer than this means that the bug made the tests hang.
limit=120
# A bug can also make a run go on forever and record everything it does. Without a limit, that takes all the
# memory there is. In KB, for each program. Linux only: macOS can't limit this.
memory=4000000

bugs=()
for bug in "${@:-$root/bugs/}"; do
  if [[ -d $bug ]]; then bugs+=("${bug%/}"/*.patch); else bugs+=("$bug"); fi
done
for i in "${!bugs[@]}"; do
  [[ -f ${bugs[i]} ]] || { echo "no such bug: ${bugs[i]}" >&2; exit 2; }
  bugs[i]=$(cd "$(dirname "${bugs[i]}")" && pwd)/$(basename "${bugs[i]}")
done

work=$(mktemp -d)
trap 'kill $(jobs -p) 2>/dev/null || true; rm -rf "$work"' EXIT

# Runs the tests in the current folder. If they take too long, stops them and everything they started.
run_tests() (
  ulimit -v "$memory" 2>/dev/null || true
  perl -e '
    my $limit = shift;
    my $pid = fork // die;
    if (!$pid) { setpgrp; exec @ARGV or die }
    $SIG{ALRM} = sub { kill "KILL", -$pid; waitpid $pid, 0; print "TOO SLOW\n"; exit 124 };
    alarm $limit; waitpid $pid, 0; exit($? ? 1 : 0);
  ' "$limit" cargo test --workspace --exclude faultline-web --locked --no-fail-fast
)

# Prints one line about one bug: a verdict, its name, what it does, and what caught it.
judge_bug() {
  local bug=$1 log=$2 name what caught
  name=$(basename "$bug" .patch)
  what=$(head -n 1 "$bug")
  if ! git apply "$bug" >"$log" 2>&1; then
    echo "BROKEN|$name|the patch no longer fits the code|"
    return
  fi
  if ! cargo test --workspace --exclude faultline-web --locked --no-run >"$log" 2>&1; then
    echo "BROKEN|$name|the code doesn't compile with this bug|"
  elif run_tests >"$log" 2>&1; then
    echo "GOT AWAY|$name|$what|"
  else
    caught=$(grep -cE '^test .* \.\.\. FAILED$' "$log" || true)
    if grep -q '^TOO SLOW$' "$log"; then
      caught="never finished"
    elif grep -q '^memory allocation of .* failed' "$log"; then
      caught="ran out of memory"
    elif ((caught == 1)); then
      caught="1 test"
    else
      caught="$caught tests"
    fi
    echo "caught|$name|$what|$caught"
  fi
  git apply -R "$bug"
}

# Shows a result at once, so that a run that is cut short still says how far it got.
show() {
  local verdict name what by
  IFS='|' read -r verdict name what by <"$1"
  printf '%-8s  %-28s  %s%s\n' "$verdict" "$name" "$what" "${by:+ ($by)}"
}

# Takes every bug whose turn it is, in a copy of its own.
worker() {
  local me=$1 i
  mkdir "$work/$me"
  cd "$root"
  git ls-files -z --cached --others --exclude-standard | tar --null -cf - -T - | tar -xf - -C "$work/$me"
  cd "$work/$me"
  export CARGO_TARGET_DIR="$work/$me/target"
  # If the tests fail without any bug, then catching one says nothing.
  if ! run_tests >"$work/$me.log" 2>&1; then
    touch "$work/not-green"
    return
  fi
  for ((i = me; i < ${#bugs[@]}; i += jobs)); do
    judge_bug "${bugs[i]}" "$work/$me.log" >"$work/result-$i"
    show "$work/result-$i"
  done
}

for ((me = 0; me < jobs && me < ${#bugs[@]}; me++)); do worker "$me" & done
wait
if [[ -e $work/not-green ]]; then
  echo "The tests fail without any planted bug, so there is no score. Run cargo test first." >&2
  exit 2
fi

caught=0
away=0
for i in "${!bugs[@]}"; do
  IFS='|' read -r verdict _ <"$work/result-$i"
  case $verdict in
    caught) caught=$((caught + 1)) ;;
    "GOT AWAY") away=$((away + 1)) ;;
  esac
done
echo
echo "$caught of ${#bugs[@]} planted bugs were caught."
((caught + away == ${#bugs[@]})) || exit 2
((away == 0))
