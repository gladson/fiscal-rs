#!/bin/sh
set -eu
root=$(mktemp -d /tmp/fiscalbr-second-checkout.XXXXXX)
trap 'rm -rf "$root"' EXIT HUP INT TERM
git init -q --bare "$root/remote.git"
git clone -q "$root/remote.git" "$root/seed"
git -C "$root/seed" config user.name Fixture
git -C "$root/seed" config user.email fixture@example.invalid
mkdir -p "$root/seed/src" "$root/seed/crates/fiscalbr-core/src" "$root/seed/crates/fiscalbr-dep" "$root/seed/crates/fiscal-napi"
printf 'pub fn facade() {}\n' > "$root/seed/src/lib.rs"
printf '[package]\nname = "fiscalbr-core"\nversion = "0.7.3"\n' > "$root/seed/crates/fiscalbr-core/Cargo.toml"
printf 'pub fn unchanged() {}\n' > "$root/seed/crates/fiscalbr-core/src/lib.rs"
printf '[package]\nname = "fiscalbr-dep"\nversion = "0.2.0"\n[dependencies]\nfiscalbr-core = { path = "../fiscalbr-core", version = "0.7.3" }\n' > "$root/seed/crates/fiscalbr-dep/Cargo.toml"
printf '[package]\nname = "fiscalbr"\nversion = "0.8.1"\n[dependencies]\nfiscalbr-core = { path = "crates/fiscalbr-core", version = "0.7.3" }\n' > "$root/seed/Cargo.toml"
printf '{"name":"@immensa3g/fiscalbr","version":"0.8.1","optionalDependencies":{"@immensa3g/fiscalbr-linux-x64-gnu":"0.8.1"}}\n' > "$root/seed/crates/fiscal-napi/package.json"
printf '[package]\nname = "fiscalbr"\nversion = "0.8.1"\n' > "$root/seed/Cargo.lock"
git -C "$root/seed" add . && git -C "$root/seed" commit -qm baseline
state="$root/release-state.json"; first=$(git -C "$root/seed" rev-parse HEAD)
./scripts/prepare-version-commit.sh "$root/seed" "$first" "$state"
test "$(sed -n 's/^version = "\([^\"]*\)"/\1/p' "$root/seed/Cargo.toml")" = 0.8.1
git -C "$root/seed" add . && git -C "$root/seed" commit -qm first-release
git -C "$root/seed" push -q origin HEAD:master
git clone -q "$root/remote.git" "$root/clean"
git -C "$root/clean" config user.name Fixture
git -C "$root/clean" config user.email fixture@example.invalid
printf 'pub fn changed() {}\n' > "$root/clean/crates/fiscalbr-core/src/lib.rs"
git -C "$root/clean" add crates/fiscalbr-core/src/lib.rs && git -C "$root/clean" commit -qm second-merge
second=$(git -C "$root/clean" rev-parse HEAD)
./scripts/prepare-version-commit.sh "$root/clean" "$second" "$state"
test "$(sed -n 's/^version = "\([^\"]*\)"/\1/p' "$root/clean/crates/fiscalbr-core/Cargo.toml")" = 0.7.4
test "$(sed -n 's/^version = "\([^\"]*\)"/\1/p' "$root/clean/crates/fiscalbr-dep/Cargo.toml")" = 0.2.1
test "$(sed -n 's/^version = "\([^\"]*\)"/\1/p' "$root/clean/Cargo.toml")" = 0.8.2
test "$(jq -r .version "$root/clean/crates/fiscal-napi/package.json")" = 0.8.2
retry=$(./scripts/reserve-release-version.sh "$state" "$second" 0.8.1); test "$(printf '%s' "$retry" | jq -r .version)" = 0.8.2
git -C "$root/clean" add Cargo.toml Cargo.lock 'crates/*/Cargo.toml' crates/fiscal-napi/package.json release-versions.json
git -C "$root/clean" commit -qm second-release
release=$(git -C "$root/clean" rev-parse HEAD)
git -C "$root/clean" show "$release:crates/fiscalbr-core/Cargo.toml" | grep -q 'version = "0.7.4"'
git -C "$root/clean" show "$release:Cargo.lock" >/dev/null
test "$(git -C "$root/clean" diff-tree --no-commit-id --name-only -r "$release" | grep -vE '^(Cargo.toml|Cargo.lock|crates/[^/]+/Cargo.toml|crates/fiscal-napi/package.json|release-versions.json)$' | wc -l | tr -d ' ')" = 0
echo 'second clean checkout version tests passed'
