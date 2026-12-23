#!/bin/sh
set -eu
root=${1:-.}
sha=${2:?merge SHA required}
state=${3:?version state required}
script_dir=$(CDPATH= cd -- "$(dirname "$0")" && pwd)
cd "$root"
test "$(git rev-parse --is-inside-work-tree)" = true
current=$(sed -n 's/^version = "\([0-9][0-9.]*\)"/\1/p' Cargo.toml | head -n 1)
had_state=false
test -s "$state" && had_state=true
record=$("$script_dir/reserve-release-version.sh" "$state" "$sha" "$current")
version=$(printf '%s' "$record" | jq -r .version)
sed -i.bak "s/^version = \"[0-9][0-9.]*\"/version = \"$version\"/" Cargo.toml
rm -f Cargo.toml.bak
node -e 'const fs=require("fs"); const p="crates/fiscal-napi/package.json"; const x=JSON.parse(fs.readFileSync(p)); x.version=process.argv[1]; for (const k of Object.keys(x.optionalDependencies||{})) x.optionalDependencies[k]=process.argv[1]; fs.writeFileSync(p, JSON.stringify(x,null,2)+"\n")' "$version"
if [ "$had_state" = true ]; then
  version_map=$(mktemp /tmp/fiscalbr-version-map.XXXXXX)
  changed_pkgs=$(mktemp /tmp/fiscalbr-changed-pkgs.XXXXXX)
  trap 'rm -f "$version_map" "$changed_pkgs"' EXIT
  git diff-tree --no-commit-id --name-only -r HEAD^ HEAD | while IFS= read -r path; do
    case "$path" in
      crates/*/*)
        dir=${path#crates/}; dir=${dir%%/*}
        manifest="crates/$dir/Cargo.toml"
        test -f "$manifest" && sed -n 's/^name = "\([^"]*\)"/\1/p' "$manifest" | head -n 1 >> "$changed_pkgs";;
      src/*|Cargo.toml) echo fiscalbr >> "$changed_pkgs";;
    esac
  done
  sort -u "$changed_pkgs" -o "$changed_pkgs"
  if test -s "$changed_pkgs"; then
    changed=true
    while [ "$changed" = true ]; do
      changed=false
      for manifest in crates/*/Cargo.toml; do
        name=$(sed -n 's/^name = "\([^"]*\)"/\1/p' "$manifest" | head -n 1)
        if ! grep -qx "$name" "$changed_pkgs" && grep -Fq -f "$changed_pkgs" "$manifest"; then
          printf '%s\n' "$name" >> "$changed_pkgs"; changed=true
        fi
      done
      sort -u "$changed_pkgs" -o "$changed_pkgs"
    done
  fi
  for manifest in crates/*/Cargo.toml; do
    name=$(sed -n 's/^name = "\([^"]*\)"/\1/p' "$manifest" | head -n 1)
    grep -qx "$name" "$changed_pkgs" || continue
    old=$(sed -n 's/^version = "\([0-9][0-9.]*\)"/\1/p' "$manifest" | head -n 1)
    case "$old" in
      *.*.*) major=${old%%.*}; rest=${old#*.}; minor=${rest%%.*}; patch=${rest#*.}; next="$major.$minor.$((patch + 1))";;
      *) echo "invalid crate version in $manifest" >&2; exit 1;;
    esac
    printf '%s\t%s\t%s\n' "$name" "$old" "$next" >> "$version_map"
    tmp_manifest="$manifest.tmp"
    awk -v n="$next" 'BEGIN{done=0} /^version = "/ && !done{$0="version = \"" n "\""; done=1} {print}' "$manifest" > "$tmp_manifest"
    mv "$tmp_manifest" "$manifest"
  done
  sort -u "$version_map" | while IFS='	' read -r dep old next; do
    for manifest in Cargo.toml crates/*/Cargo.toml; do
      package_name=$(sed -n 's/^name = "\([^"]*\)"/\1/p' "$manifest" | head -n 1)
      test "$package_name" = "$dep" && continue
      tmp_manifest="$manifest.tmp"
      awk -v dep="$dep" -v old="$old" -v newver="$next" '
        index($0, dep) && index($0, "version = \"" old "\"") { sub("version = \\\"" old "\\\"", "version = \\\"" newver "\\\"") }
        { print }
      ' "$manifest" > "$tmp_manifest"
      mv "$tmp_manifest" "$manifest"
    done
  done
fi
cargo generate-lockfile
git diff --name-only | grep -Ev '^(Cargo.toml|Cargo.lock|crates/[^/]+/Cargo.toml|crates/fiscal-napi/package.json|release-versions.json)$' && { echo 'version commit would alter product files' >&2; exit 1; } || :
jq -n --arg sha "$sha" --arg version "$version" --argjson record "$record" '{merge_sha:$sha,version:$version,record:$record}' > release-versions.json
echo "prepared version $version for $sha"
