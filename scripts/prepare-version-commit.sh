#!/bin/sh
set -eu
root=${1:-.}
sha=${2:?merge SHA required}
state=${3:?version state required}
script_dir=$(CDPATH= cd -- "$(dirname "$0")" && pwd)
cd "$root"
test "$(git rev-parse --is-inside-work-tree)" = true
current=$(sed -n 's/^version = "\([0-9][0-9.]*\)"/\1/p' Cargo.toml | head -n 1)
record=$("$script_dir/reserve-release-version.sh" "$state" "$sha" "$current")
version=$(printf '%s' "$record" | jq -r .version)
sed -i.bak "s/^version = \"[0-9][0-9.]*\"/version = \"$version\"/" Cargo.toml
rm -f Cargo.toml.bak
node -e 'const fs=require("fs"); const p="crates/fiscal-napi/package.json"; const x=JSON.parse(fs.readFileSync(p)); x.version=process.argv[1]; for (const k of Object.keys(x.optionalDependencies||{})) x.optionalDependencies[k]=process.argv[1]; fs.writeFileSync(p, JSON.stringify(x,null,2)+"\n")' "$version"
cargo generate-lockfile
git diff --name-only | grep -Ev '^(Cargo.toml|Cargo.lock|crates/fiscal-napi/package.json|release-versions.json)$' && { echo 'version commit would alter product files' >&2; exit 1; } || :
jq -n --arg sha "$sha" --arg version "$version" --argjson record "$record" '{merge_sha:$sha,version:$version,record:$record}' > release-versions.json
echo "prepared version $version for $sha"
