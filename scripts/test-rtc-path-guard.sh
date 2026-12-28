#!/bin/sh
# Testa o guard de pre-push com `git push` real em repositório temporário.
# Usa os hooks deste checkout e não usa rede: um ssh falso faz o papel do GitHub e
# entrega o repositório local.
set -eu
hooks=$(CDPATH= cd -- "$(dirname "$0")/../.githooks" && pwd)
work=$(mktemp -d /tmp/rtc-guard-test.XXXXXX)
trap 'rm -rf "$work"' EXIT HUP INT TERM
unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE 2>/dev/null || true
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1 GIT_SSH_VARIANT=simple
export GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@example.invalid GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@example.invalid
export SERVER="$work/server.git" GIT_SSH_COMMAND="$work/ssh"
cat > "$work/ssh" <<'SSH'
#!/bin/sh
for last; do :; done
case "$last" in
  git-upload-pack*) [ -z "${FAIL_FETCH-}" ] || { echo 'ssh: sem rede' >&2; exit 255; }; exec git-upload-pack "$SERVER" ;;
  git-receive-pack*) exec git-receive-pack "$SERVER" ;;
esac
exit 1
SSH
chmod +x "$work/ssh"
PATH="$(git --exec-path):$PATH"; export PATH
url=git@github.com:gladson/fiscal-rs.git
pass=0; bad=0; n=0

git init -q --bare -b master "$SERVER"
git -C "$SERVER" config receive.denyDeleteCurrent ignore
git init -q -b master "$work/repo"; cd "$work/repo"
git remote add origin "$url"
mkdir .githooks; cp "$hooks"/* .githooks/; echo .githooks > .git/info/exclude
put() { mkdir -p "$(dirname "$1")"; seq 1 40 > "$1"; echo "${2-$1}" >> "$1"; git add -A; git commit -qm "${3-altera $1}"; }
setup_push() { git -c core.hooksPath=/dev/null push -q "$@" 2>/dev/null; }
# História herdada: path proibido no passado (branch legado) e ponta saneada (master).
put README.md; put .claude/memory/MEMORY.md; git branch legado
git rm -rq .claude; git commit -qm saneia; put docs/guia.md
setup_push origin master legado; git fetch -q origin

new() { n=$((n + 1)); b="t$n"; git checkout -q -f -B "$b" "${1:-origin/master}"; }
# check <permitido|bloqueado> <descrição> [mensagem esperada] -- <args do push>
check() {
  want=$1; what=$2; msg=; [ "$3" = -- ] || { msg=$3; shift; }; shift 3
  if git -c core.hooksPath=.githooks push "$@" > "$work/out" 2>&1; then got=permitido; else got=bloqueado; fi
  # Sem mensagem esperada, a recusa tem de vir do path, não do baseline.
  if [ -n "$msg" ]; then grep -q "$msg" "$work/out" || got="$got por outro motivo"
  elif grep -q BLOQUEADO: "$work/out"; then got="$got pelo baseline"; fi
  if [ "$got" = "$want" ]; then
    pass=$((pass + 1)); echo "ok     $want: $what"
  else bad=$((bad + 1)); echo "FALHOU esperado $want, veio $got: $what"; sed 's/^/         /' "$work/out" | head -4; fi
}

echo '-- branch nova'
new; put README.md novo; check permitido 'path herdado no origin, ponta saneada, commit só no README' -- origin "$b"
new; check permitido 'nenhum commit novo' -- origin "$b"
new; put .claude/a.md; check bloqueado 'inclusão em .claude/' -- origin "$b"
new; put specs/rtc-nfe-nfce/a.md; check bloqueado 'inclusão em specs/rtc-nfe-nfce/' -- origin "$b"
new; put .claude/a.md; git rm -rq .claude; git commit -qm tira; put README.md x; check bloqueado 'inclusão seguida de remoção' -- origin "$b"
new; put specs/rtc-nfe-nfce/a.md; git rm -rq specs; git commit -qm tira; check bloqueado 'inclusão seguida de remoção em specs/' -- origin "$b"
new; mkdir -p .claude; git mv docs/guia.md .claude/guia.md; git commit -qm mv; check bloqueado 'renomeação para dentro do path proibido' -- origin "$b"
new; put 'docs/meu guia.md'; mkdir -p .claude; git mv 'docs/meu guia.md' .claude/g.md; git commit -qm mv; check bloqueado 'renomeação para dentro, origem com espaço' -- origin "$b"
new origin/legado; git mv .claude/memory/MEMORY.md docs-m.md; git commit -qm mv; check bloqueado 'renomeação para fora do path proibido' -- origin "$b"
new origin/legado; git mv .claude/memory/MEMORY.md .claude/m.md; git commit -qm mv; check bloqueado 'renomeação dentro do path proibido' -- origin "$b"
new origin/legado; put .claude/memory/MEMORY.md mudou; check bloqueado 'alteração de path proibido herdado' -- origin "$b"
new origin/legado; git rm -rq .claude; git commit -qm saneia2; check permitido 'só remoção de path proibido herdado' -- origin "$b"
new; put .claude/memória.md; check bloqueado 'inclusão com acento no nome' -- origin "$b"
new; put '.claude/com espaço "x".md'; check bloqueado 'inclusão com espaço e aspas no nome' -- origin "$b"
new; put lado.md; new; put .claude/a.md; git rm -rq .claude; git commit -qm tira; s=$b; new; put README.md m; git merge -q --no-ff -m junta "$s"; check bloqueado 'merge que traz a inclusão pelo segundo pai' -- origin "$b"
new; put README.md m; git merge -q --no-ff --no-commit origin/legado >/dev/null 2>&1 || true; mkdir -p .claude; echo x > .claude/evil.md; echo r > README.md; git add -A; git commit -qm evil; check bloqueado 'inclusão feita no próprio commit de merge' -- origin "$b"
n=$((n + 1)); b="t$n"; git checkout -q --orphan "$b"; git rm -rqf . ; put .claude/a.md; check bloqueado 'raiz nova com path proibido' -- origin "$b"
new; put .claude/a.md; git rm -rq .claude; git commit -qm tira; git tag -a -m v v-ruim; check bloqueado 'tag nova com inclusão na história' -- origin v-ruim
new; put README.md tag; git tag -a -m v v-boa; check permitido 'tag nova limpa' -- origin v-boa
new; put README.md boa; g=$b; new; put .claude/a.md; check bloqueado 'duas branches novas, a segunda proibida' -- origin "$g" "$b"

echo '-- baseline'
new; put .claude/a.md; git update-ref refs/remotes/origin/falsa HEAD; put README.md f; check bloqueado 'ref local origin/* que o servidor não tem' -- origin "$b"
git update-ref -d refs/remotes/origin/falsa
new; put README.md f; check permitido 'controle: mesma branch com baseline disponível' -- origin "$b"
new; put README.md f2; FAIL_FETCH=1; export FAIL_FETCH; check bloqueado 'leitura do origin falhou' 'ler as branches do origin' -- origin "$b"; unset FAIL_FETCH
git -C "$SERVER" branch -m master principal; check bloqueado 'origin sem master' 'única branch master' -- origin "$b"; git -C "$SERVER" branch -m principal master
old=$(git -C "$SERVER" rev-parse master); t=$(git -C "$SERVER" commit-tree -p "$old" -m outro "$old^{tree}")
git -C "$SERVER" update-ref refs/heads/outra "$t"; check permitido 'outra branch do origin ausente no clone' -- origin "$b"
new; put README.md f3; git -C "$SERVER" update-ref refs/heads/master "$t"; check bloqueado 'master do origin ausente no clone' 'git fetch origin' -- origin "$b"
git -C "$SERVER" update-ref refs/heads/master "$old"
check bloqueado 'destino que não é o origin autorizado' 'só pode ir para o origin' -- git@github.com:outro/fiscal-rs.git "$b"

echo '-- branch existente e exclusão (política atual)'
new; setup_push origin "$b"; put README.md e; check permitido 'commit só no README' -- origin "$b"
FAIL_FETCH=1; export FAIL_FETCH; put README.md e2; check permitido 'não consulta o origin' -- origin "$b"; unset FAIL_FETCH
put .claude/a.md; check bloqueado 'inclusão proibida' -- origin "$b"
git rm -rq .claude; git commit -qm tira; check bloqueado 'inclusão seguida de remoção' -- origin "$b"
new; put README.md a; setup_push origin "$b"; git reset -q --hard origin/master; put README.md b; check bloqueado 'reescrita com --force' -- --force origin "$b"
new; setup_push origin "$b"; check permitido 'exclusão de branch' -- origin ":$b"
new origin/legado; setup_push origin "$b"; git mv .claude/memory/MEMORY.md m.md; git commit -qm mv; check permitido 'renomeação para fora (lacuna atual, mantida)' -- origin "$b"

[ "$bad" = 0 ] || { echo "$bad de $((pass + bad)) casos do guard falharam" >&2; exit 1; }
echo "path guard tests passed ($pass)"
