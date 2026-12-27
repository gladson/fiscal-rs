# Simula quais jobs do publish.yml rodam, avaliando cada `if` com a regra do
# GitHub: sem uma função de status, a condição recebe um success() implícito, que
# exige sucesso de TODA a cadeia de needs, e não só dos needs diretos.
#   ruby simulate-workflow-jobs.rb WORKFLOW pull_request|workflow_dispatch [JOB_QUE_FALHA]
require 'yaml'
file, event, failing = ARGV
jobs = YAML.load_file(file).fetch('jobs')
needs = ->(name) { Array(jobs[name]['needs']) }
ancestors = ->(name) { needs.(name).flat_map { |n| [n, *ancestors.(n)] }.uniq }
github = { 'github.event_name' => event, 'github.repository' => 'o/r' }
if event == 'pull_request'
  github.update('github.event.pull_request.merged' => true, 'github.event.pull_request.base.ref' => 'deploy',
                'github.event.pull_request.head.ref' => 'master', 'github.event.pull_request.head.repo.full_name' => 'o/r')
end
results = {}
until results.size == jobs.size
  name = jobs.keys.find { |j| !results.key?(j) && needs.(j).all? { |n| results.key?(n) } }
  ok = ancestors.(name).all? { |a| results[a] == 'success' }
  condition = jobs[name]['if'].to_s.sub(/\A\$\{\{(.*)\}\}\z/m, '\1').strip
  status_function = condition.match?(/\b(always|cancelled|success|failure)\(\)/)
  ruby = condition.empty? ? 'true' : condition
  ruby = ruby.gsub(/\b(always|cancelled|success)\(\)/) { { 'always' => 'true', 'cancelled' => 'false', 'success' => ok.to_s }[$1] }
  ruby = ruby.gsub(/'[^']*'|\bneeds\.([\w-]+)\.result|\bgithub(?:\.\w+)+/) do |token|
    next token if token.start_with?("'")
    ($1 ? results.fetch($1) : github[token]).inspect
  end
  raise "expressão não suportada em #{name}: #{ruby}" unless ruby.gsub(/'[^']*'|"[^"]*"/, '').match?(/\A(?:true|false|nil|&&|\|\||==|!=|!|[()\s])*\z/)
  runs = eval(ruby) && (status_function || ok)
  results[name] = runs ? (name == failing ? 'failure' : 'success') : 'skipped'
end
jobs.each_key { |j| puts "#{j} #{results[j]}" }
