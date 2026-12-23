#!/bin/sh
set -eu
root=$(mktemp -d /tmp/fiscalbr-version-prepare.XXXXXX)
mkdir -p "$root/crates/fiscal-napi"
for n in core crypto sefaz xsd cte mdfe nfse nfse-mun extra unrelated; do mkdir -p "$root/crates/fiscalbr-$n"; printf '[package]\nname = "fiscalbr-%s"\nversion = "0.1.1"\n' "$n" > "$root/crates/fiscalbr-$n/Cargo.toml"; done
printf '[dependencies]\nfiscal_core = { package = "fiscalbr-core", version = "0.1.1" }\n' >> "$root/crates/fiscalbr-extra/Cargo.toml"
mkdir -p "$root/src"
printf 'pub fn fixture() {}\n' > "$root/src/lib.rs"
printf '[package]\nname = "fixture"\nversion = "0.8.1"\n' > "$root/Cargo.toml"
printf '{"name":"@immensa3g/fiscalbr","version":"0.8.1","optionalDependencies":{"x":"0.8.1"}}\n' > "$root/crates/fiscal-napi/package.json"
printf '[package]\nname = "fixture"\nversion = "0.8.1"\n' > "$root/Cargo.lock"
(cd "$root" && git init -q && git config user.email test@example.invalid && git config user.name Test && git add . && git commit -qm init)
sha=$(printf 'a%.0s' $(seq 1 40)); state="$(mktemp -u /tmp/fiscalbr-version-test-state.XXXXXX)"
./scripts/prepare-version-commit.sh "$root" "$sha" "$state"
test "$(sed -n 's/^version = "\([^"]*\)"/\1/p' "$root/Cargo.toml")" = 0.8.1
test "$(jq -r .version "$root/crates/fiscal-napi/package.json")" = 0.8.1
retry=$(./scripts/reserve-release-version.sh "$state" "$sha" 0.8.1); test "$(printf '%s' "$retry" | jq -r .version)" = 0.8.1
git -C "$root" add . && git -C "$root" commit -qm first-release
mkdir -p "$root/crates/fiscalbr-core/src"; printf 'pub fn changed() {}\n' > "$root/crates/fiscalbr-core/src/lib.rs"
git -C "$root" add . && git -C "$root" commit -qm second-merge
sha2=$(printf 'b%.0s' $(seq 1 40)); ./scripts/prepare-version-commit.sh "$root" "$sha2" "$state"
test "$(sed -n 's/^version = "\([^"]*\)"/\1/p' "$root/crates/fiscalbr-core/Cargo.toml")" = 0.1.2
test "$(sed -n 's/^version = "\([^\"]*\)"/\1/p' "$root/crates/fiscalbr-extra/Cargo.toml")" = 0.1.2
test "$(sed -n 's/^version = "\([^\"]*\)"/\1/p' "$root/crates/fiscalbr-unrelated/Cargo.toml")" = 0.1.1
grep -q 'version = "0.1.2"' "$root/crates/fiscalbr-extra/Cargo.toml"
git -C "$root" add Cargo.toml Cargo.lock 'crates/*/Cargo.toml' crates/fiscal-napi/package.json release-versions.json
git -C "$root" commit -qm release-versioned-metadata
release_sha=$(git -C "$root" rev-parse HEAD)
git -C "$root" show "$release_sha:crates/fiscalbr-core/Cargo.toml" | grep -q 'version = "0.1.2"'
git -C "$root" show "$release_sha:Cargo.lock" >/dev/null
git -C "$root" diff-tree --no-commit-id --name-only -r "$release_sha" | while IFS= read -r path; do
  case "$path" in Cargo.toml|Cargo.lock|crates/*/Cargo.toml|crates/fiscal-napi/package.json|release-versions.json) ;; *) exit 1 ;; esac
done
echo 'version preparation tests passed'
