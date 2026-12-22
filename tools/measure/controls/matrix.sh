#!/bin/bash
# Repeats the measuring tool over targets and typing rhythms and prints one
# line per run. Takes over the keyboard for as long as it runs. Run from the
# repository root with a measure binary built.
#
#   tools/measure/controls/matrix.sh <runs> [measure options]
#
# Stops when two runs in a row could not be concluded, or when the names in
# the user's Desktop, Documents or Downloads change.
set -uo pipefail
cd "$(dirname "$0")/../../.."
runs=${1:?number of runs}
shift
measure=tools/measure/.build/release/measure

names() { find ~/Desktop ~/Documents ~/Downloads -maxdepth 1 | sort | shasum | cut -c1-12; }
before=$(names)
stops=0

targets=(
    "field marks"
    "document com.apple.TextEdit marks"
    "terminal com.apple.Terminal marks"
    "terminal com.googlecode.iterm2 marks"
)
rhythms=("--gap-ms 80" "--gap-ms 30" "--gap-ms 30 --overlap")

for target in "${targets[@]}"; do
    for rhythm in "${rhythms[@]}"; do
        for run in $(seq 1 "$runs"); do
            # shellcheck disable=SC2086
            out=$("$measure" $target $rhythm "$@" 2>&1)
            code=$?
            wrong=$(grep -E 'WRONG|STOP|known limit' <<< "$out" | tr '\n' ';')
            printf '%s | %s | run %s | exit %s | ok %s | %s\n' "$target" "$rhythm" "$run" "$code" "$(grep -c ': ok' <<< "$out")" "$wrong"
            if [ "$code" = 3 ]; then stops=$((stops + 1)); else stops=0; fi
            if [ "$stops" -ge 2 ]; then
                echo "ABORT: two runs in a row stopped"
                exit 3
            fi
            sleep 1
        done
    done
    if [ "$(names)" != "$before" ]; then
        echo "ABORT: names in Desktop, Documents or Downloads changed"
        exit 4
    fi
done
echo "done: names in the user's folders unchanged"
