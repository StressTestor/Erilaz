#!/usr/bin/env bash
# Everything GOAL.md section 9 asks for, in one command. Every check runs, whatever the
# ones before it found, and the exit code is nonzero when any of them failed.
#
#   scripts/verify.sh           on this tree
#   scripts/verify.sh --clean   on a fresh clone of the last commit
set -uo pipefail
cd "$(dirname "$0")/.."

if [ "${1:-}" = "--clean" ]; then
    dir=$(mktemp -d)
    trap 'rm -rf "$dir"' EXIT
    git clone --quiet . "$dir/erilaz" || exit 1
    echo "clean checkout of $(git rev-parse --short HEAD)"
    "$dir/erilaz/scripts/verify.sh"
    exit $?
fi

failed=()
check() {
    local name=$1
    shift
    local log
    log=$(mktemp)
    if "$@" >"$log" 2>&1; then
        local passed
        passed=$(grep -oE '[0-9]+ passed' "$log" | awk '{ n += $1 } END { if (n) print " (" n " tests)" }')
        echo "ok      $name$passed"
    else
        echo "FAILED  $name"
        tail -n 60 "$log"
        failed+=("$name")
    fi
    rm -f "$log"
}

# Run every example as a user does, apart from the test that also does.
examples() {
    local bin=target/debug/erilaz n=0
    cargo build --quiet -p erilaz || return 1
    for source in examples/[0-9]*.erz; do
        case $source in *.ascii.erz) continue ;; esac
        local base=${source%.erz} flags status=0 want=0
        flags=$(awk -v f="$(basename "$source")" '$1 == f { $1 = ""; print }' examples/MANIFEST)
        # shellcheck disable=SC2086 # the flags are words
        diff <($bin run $flags "$source" 2>/dev/null) "$base.out" || return 1
        # shellcheck disable=SC2086
        $bin run $flags "$source" >/dev/null 2>&1 || status=$?
        [ -f "$base.status" ] && want=$(cat "$base.status")
        [ "$status" = "$want" ] || { echo "$source ended with $status"; return 1; }
        n=$((n + 1))
    done
    [ "$n" -ge 8 ] || { echo "only $n examples"; return 1; }
}

t() { cargo test --quiet -p erilaz --test "$@"; }

check "1  formatting"                       cargo fmt --all -- --check
check "1  lints"                            cargo clippy --quiet --workspace --all-targets -- -D warnings
check "1  every test"                       cargo test --quiet --workspace
check "2  examples run as expected"         examples
check "2  examples, in both spellings"      t examples
check "3  one tree for both spellings"      t examples -- same_ast
check "4  the formatter, by the command"    t fmt_properties
check "4  the formatter, on its own"        cargo test --quiet -p erilaz-fmt
check "5  ill-typed programs never run"     t ill_typed
check "6  no input takes it down"           t robustness
check "7  grants"                           t privilege
check "8  nothing unsafe or undone"         t tree_audit
check "9  the spec matches the code"        t spec_tables
check "9  every diagnostic code"            cargo test --quiet -p erilaz-core
check "10 PROGRESS.md names its evidence"   t progress_commands
check "11 digests and encodings"            cargo test --quiet -p erilaz-runtime
check "   README.md is true"                t readme
check "11 budgets"                          t budgets

if [ ${#failed[@]} -gt 0 ]; then
    echo
    echo "${#failed[@]} of the checks failed"
    exit 1
fi
echo
echo "every check passed"
