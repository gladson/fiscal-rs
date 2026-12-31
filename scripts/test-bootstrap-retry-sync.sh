#!/bin/sh
set -eu
. ./scripts/registry.sh
root=$(mktemp -d /tmp/fiscalbr-bootstrap.XXXXXX)
trap 'rm -rf "$root"' EXIT HUP INT TERM
git init --bare -q "$root/remote.git"
git clone -q "$root/remote.git" "$root/work"
git -C "$root/work" config user.name Fixture
git -C "$root/work" config user.email fixture@example.invalid
printf '[package]\nname = "fixture"\nversion = "0.8.1"\n' > "$root/work/Cargo.toml"
git -C "$root/work" add Cargo.toml && git -C "$root/work" commit -qm bootstrap
git -C "$root/work" branch -M master
git -C "$root/work" push -q origin master
if git --git-dir="$root/remote.git" show-ref --verify --quiet refs/heads/deploy; then
  echo 'deploy unexpectedly existed before bootstrap' >&2; exit 1
fi
git -C "$root/work" push -q origin master:deploy
printf '# release metadata\n' >> "$root/work/Cargo.toml"
git -C "$root/work" add Cargo.toml && git -C "$root/work" commit -qm release-metadata
git -C "$root/work" push -q origin master
git -C "$root/work" fetch -q origin deploy
test -n "$(git -C "$root/work" diff origin/deploy..master -- Cargo.toml)"
git -C "$root/work" checkout -qb deploy origin/deploy
git -C "$root/work" merge --no-ff -qm 'merge master into deploy' origin/master
merge_sha=$(git -C "$root/work" rev-parse HEAD)
event=$(printf '{"merged":true,"base":{"ref":"deploy"},"head":{"ref":"master","repo":{"full_name":"gladson/fiscal-rs"}},"merge_commit_sha":"%s"}' "$merge_sha")
run='{"id":42,"path":".github/workflows/publish.yml","event":"pull_request","head_branch":"master","head_repository":{"full_name":"gladson/fiscal-rs"}}'
GITHUB_REPOSITORY=gladson/fiscal-rs RETRY_RUN_JSON="$run" RETRY_PR_JSON="$event" ./scripts/validate-retry.sh "$merge_sha" 42 >/dev/null

plan_root="$root/plan"; mkdir -p "$plan_root/npm" "$plan_root/crate"
for i in $(seq 1 "$expected_npm_count"); do printf 'npm-%s\n' "$i" > "$plan_root/npm/$i.tgz"; done
for p in $crate_order; do printf 'crate-%s\n' "$p" > "$plan_root/crate/$p.crate"; done
sha=$(printf 'a%.0s' $(seq 1 40)); ./scripts/write-publication-plan.sh "$sha" 0.8.1 "$plan_root/npm" "$plan_root/plan.json" "$plan_root/crate"
remote=$(jq -c '{(.tarballs[0].tarball):.tarballs[0].sha256,(.crates[0].crate):.crates[0].sha256}' "$plan_root/plan.json")
expected_absent=$((expected_artifact_count - 2))
REMOTE_PUBLICATIONS_JSON="$remote" ./scripts/check-publication-plan.sh "$plan_root/plan.json" | grep -q "absent=$expected_absent equal=2"
bad=$(printf '%s' "$remote" | jq -c 'to_entries | .[0].value="different" | from_entries')
if REMOTE_PUBLICATIONS_JSON="$bad" ./scripts/check-publication-plan.sh "$plan_root/plan.json"; then exit 1; fi
if REMOTE_NETWORK_ERROR=1 ./scripts/check-publication-plan.sh "$plan_root/plan.json"; then exit 1; fi

verify_line=$(grep -n 'verify-release-inputs.sh release-manifest' .github/workflows/publish.yml | head -n1 | cut -d: -f1)
publish_line=$(grep -n 'publish-crate-archives.sh' .github/workflows/publish.yml | head -n1 | cut -d: -f1)
test "$verify_line" -lt "$publish_line"
./scripts/check-sync-diff.sh Cargo.toml Cargo.lock crates/fiscal-napi/package.json release-versions.json
if ./scripts/check-sync-diff.sh src/lib.rs; then exit 1; fi
echo 'bootstrap bare, retry partial, sync guard and pre-publish ordering tests passed'
