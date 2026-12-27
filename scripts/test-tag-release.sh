#!/bin/sh
set -eu
root=$(mktemp -d /tmp/fiscalbr-tag-release.XXXXXX)
trap 'rm -rf "$root"' EXIT HUP INT TERM
script=$(pwd)/scripts/tag-release.sh
mkdir "$root/bin" "$root/releases"
# gh falso: uma release é um arquivo; criar duas vezes falha, como no GitHub.
cat > "$root/bin/gh" <<'GH'
#!/bin/sh
case "$2" in
  view) test -e "$RELEASES/$3";;
  create) test ! -e "$RELEASES/$3" || { echo 'release already exists' >&2; exit 1; }; echo x >> "$RELEASES/created"; : > "$RELEASES/$3";;
esac
GH
chmod +x "$root/bin/gh"; export PATH="$root/bin:$PATH" RELEASES="$root/releases"
git init -q --bare "$root/remote.git"; git clone -q "$root/remote.git" "$root/work" 2>/dev/null; cd "$root/work"
git config core.hooksPath /dev/null; git config user.name Fixture; git config user.email fixture@example.invalid
git commit -q --allow-empty -m um; one=$(git rev-parse HEAD); git commit -q --allow-empty -m dois; two=$(git rev-parse HEAD)
git push -q origin HEAD
remote_tag() { git ls-remote origin "refs/tags/$1" | cut -f1; }

# Cria no SHA da release, mesmo com outro commit em checkout.
"$script" 1.0.0 "$one" >/dev/null 2>&1; object=$(remote_tag v1.0.0)
test "$(git --git-dir="$root/remote.git" rev-parse 'v1.0.0^{commit}')" = "$one"
# Repetir não recria nem a tag nem a release.
"$script" 1.0.0 "$one" >/dev/null; test "$(remote_tag v1.0.0)" = "$object"; test "$(wc -l < "$RELEASES/created" | tr -d ' ')" = 1
# Tag em outro commit é erro e não é movida.
if "$script" 1.0.0 "$two" 2>/dev/null; then exit 1; fi
test "$(remote_tag v1.0.0)" = "$object"
# Tag criada sem a release: só a release é completada. Vale para tag leve.
git tag v1.1.0 "$two"; git push -q origin v1.1.0
"$script" 1.1.0 "$two" >/dev/null; test -e "$RELEASES/v1.1.0"
echo 'idempotent tag and release tests passed'
