#!/bin/sh
set -eu
root=$(mktemp -d /tmp/fiscalbr-version-prepare.XXXXXX)
mkdir -p "$root/crates/fiscal-napi"
for n in core crypto sefaz xsd cte mdfe nfse nfse-mun extra; do mkdir -p "$root/crates/fiscalbr-$n"; printf '[package]\nname = "fiscalbr-%s"\nversion = "0.1.1"\n' "$n" > "$root/crates/fiscalbr-$n/Cargo.toml"; done
mkdir -p "$root/src"
printf 'pub fn fixture() {}\n' > "$root/src/lib.rs"
printf '[package]\nname = "fixture"\nversion = "0.8.1"\n' > "$root/Cargo.toml"
printf '{"name":"@immensa3g/fiscalbr","version":"0.8.1","optionalDependencies":{"x":"0.8.1"}}\n' > "$root/crates/fiscal-napi/package.json"
printf '[package]\nname = "fixture"\nversion = "0.8.1"\n' > "$root/Cargo.lock"
(cd "$root" && git init -q && git config user.email test@example.invalid && git config user.name Test && git add . && git commit -qm init)
sha=$(printf 'a%.0s' $(seq 1 40)); state="$root/state.json"
./scripts/prepare-version-commit.sh "$root" "$sha" "$state"
test "$(sed -n 's/^version = "\([^"]*\)"/\1/p' "$root/Cargo.toml")" = 0.8.1
test "$(jq -r .version "$root/crates/fiscal-napi/package.json")" = 0.8.1
retry=$(./scripts/reserve-release-version.sh "$state" "$sha" 0.8.1); test "$(printf '%s' "$retry" | jq -r .version)" = 0.8.1
sha2=$(printf 'b%.0s' $(seq 1 40)); ./scripts/prepare-version-commit.sh "$root" "$sha2" "$state"
test "$(sed -n 's/^version = "\([^"]*\)"/\1/p' "$root/crates/fiscalbr-core/Cargo.toml")" = 0.1.2
echo 'version preparation tests passed'
