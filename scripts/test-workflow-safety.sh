#!/bin/sh
set -eu
publish=.github/workflows/publish.yml
if grep -Eq '^  push:' "$publish"; then echo 'publish workflow has push trigger' >&2; exit 1; fi
grep -q 'github.event.pull_request.merged == true' "$publish"
grep -q 'github.event.pull_request.base.ref == '\''deploy'\''' "$publish"
grep -q 'github.event.pull_request.head.ref == '\''master'\''' "$publish"
grep -q 'github.event_name == '\''workflow_dispatch'\''' "$publish"
if grep -Eq 'CARGO_REGISTRY_TOKEN|NPM_TOKEN|NODE_AUTH_TOKEN' .github/workflows/ci.yml .github/workflows/release-plz.yml; then
  echo 'CI/release-plz exposes registry credentials' >&2; exit 1
fi
grep -q 'CARGO_REGISTRY_TOKEN' "$publish"
grep -q 'NPM_TOKEN' "$publish"

check_windows_sh_shells() {
  ruby -ryaml - "$@" <<'RUBY'
def has_windows?(obj)
  case obj
  when String
    obj.downcase.include?('windows')
  when Array
    obj.any? { |v| has_windows?(v) }
  when Hash
    obj.values.any? { |v| has_windows?(v) }
  else
    false
  end
end

errors = []
ARGV.each do |path|
  data = YAML.load_file(path)
  wf_shell = data.dig('defaults', 'run', 'shell')
  (data['jobs'] || {}).each do |job_id, job|
    next unless job.is_a?(Hash)
    runs_on_windows = has_windows?(job['runs-on']) || has_windows?(job.dig('strategy', 'matrix'))
    next unless runs_on_windows

    job_shell = job.dig('defaults', 'run', 'shell') || wf_shell
    (job['steps'] || []).each_with_index do |step, idx|
      next unless step.is_a?(Hash) && step['run'].is_a?(String)
      next unless step['run'] =~ %r{(?:^|[\s;&|()"'])(?:\.?/|\.\./)*scripts/[^\s"']+\.sh\b}

      shell = step['shell'] || job_shell
      unless shell == 'bash'
        label = step['name'] || "step ##{idx + 1}"
        errors << "#{path}: job '#{job_id}' (#{label}) executa script .sh em runner Windows sem shell: bash (encontrado: #{shell.inspect})"
      end
    end
  end
end

unless errors.empty?
  errors.each { |e| warn e }
  exit 1
end
RUBY
}

check_windows_sh_shells .github/workflows/publish.yml .github/workflows/canary.yml

# Garante que a verificação falha se um step com .sh em runner Windows omitir shell: bash.
tmp_wf=$(mktemp /tmp/fiscalbr-win-shell-guard.XXXXXX)
trap 'rm -f "$tmp_wf"' EXIT HUP INT TERM
cat > "$tmp_wf" <<'YAML'
name: Fixture
on: workflow_dispatch
jobs:
  build:
    strategy:
      matrix:
        runner: [ubuntu-24.04, windows-2022]
    runs-on: ${{ matrix.runner }}
    steps:
      - name: Minify without bash
        run: ./scripts/minify-napi-loader.sh
YAML
if check_windows_sh_shells "$tmp_wf" 2>/dev/null; then
  echo 'windows shell guard failed to reject .sh step without shell: bash' >&2
  exit 1
fi

echo 'workflow safety gates passed: no push publisher, PR publish requires merged master->deploy, CI has no registry credentials, Windows .sh steps require shell: bash'
