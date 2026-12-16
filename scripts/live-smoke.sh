#!/bin/sh
# Explicitly consumes subscription quota. Never run from build, packaging or CI.
set -eu
[ "${1-}" = "--use-subscription" ] || { echo 'Pass --use-subscription and a provider name'; exit 2; }
case "${2-}" in claude|codex) ;; *) echo 'Choose claude or codex'; exit 2;; esac
app=${ARCHSH_EXE:-"$PWD/target/debug/archsh"}
gitdir=$(mktemp -d /tmp/archsh-live.XXXXXXXX)
echo "Disposable project $gitdir"
cd "$gitdir"
export ARCHSH_HOME="$gitdir/.state"
git init -q
printf '# Sample\n\nThis project has a single README.\n' > README.md
git add README.md
git -c user.email=fixture@local.invalid -c user.name=Fixture -c core.hooksPath=/dev/null commit -qm fixture
feature='Plan a small edit adding a Usage heading and one example sentence to README.md. One part and one assignment. Use only the selected provider. No tools or questions. Keep the plan and all fields short.'
"$app" preview "$feature"
key=$("$app" plan "$2" "$feature")
"$app" review "$key"
