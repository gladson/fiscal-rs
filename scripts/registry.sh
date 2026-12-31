# Consultas aos registros, para ser incluído com `.` pelos scripts de release.
# Os endpoints são configuráveis para que os testes usem registros falsos.
crate_index=${CRATE_INDEX_ENDPOINT-https://index.crates.io}
crate_download=${CRATE_DOWNLOAD_ENDPOINT-https://static.crates.io/crates}
npm_registry=${NPM_REGISTRY_ENDPOINT-https://registry.npmjs.org}
# O crates.io responde 403 ao User-Agent padrão do curl.
registry_user_agent='crate-release-publisher/1.0'

# Ordem topológica, incluindo dev-dependencies: o crates.io recusa um crate cuja
# dependência ainda não exista, e fiscalbr-core tem fiscalbr-xsd como dev-dependency.
crate_order='fiscalbr-xsd fiscalbr-core fiscalbr-ibscbs fiscalbr-crypto fiscalbr-cte fiscalbr-mdfe fiscalbr-sefaz fiscalbr-nfse fiscalbr-nfse-mun fiscalbr-nfse-via fiscalbr-ini fiscalbr-pdf fiscalbr'
npm_packages='@immensa3g/fiscalbr @immensa3g/fiscalbr-linux-x64-gnu @immensa3g/fiscalbr-linux-arm64-gnu @immensa3g/fiscalbr-win32-x64-msvc'

# Contagens derivadas dinamicamente de $crate_order e $npm_packages.
registry_word_count() {
  # shellcheck disable=SC2086
  set -- $1
  printf '%s' "$#"
}
expected_crate_count=$(registry_word_count "$crate_order")
expected_npm_count=$(registry_word_count "$npm_packages")
expected_artifact_count=$((expected_crate_count + expected_npm_count))

# Imprime o corpo de $1, ou nada se o recurso não existe. Falha se o registro
# não respondeu: ausência e indisponibilidade não podem ser confundidas.
registry_get() {
  registry_body=$(mktemp /tmp/registry-body.XXXXXX)
  registry_code=$(curl --silent --show-error --location --retry 2 --max-time 60 -A "$registry_user_agent" -o "$registry_body" -w '%{http_code}' "$1") || registry_code=000
  case "$registry_code" in
    200) cat "$registry_body"; rm -f "$registry_body";;
    404|410|451) rm -f "$registry_body";;
    *) rm -f "$registry_body"; echo "registry unavailable ($registry_code): $1" >&2; return 1;;
  esac
}

# Versões do crate $1 no índice esparso, uma linha JSON por versão.
crate_entries() {
  registry_get "$crate_index/$(printf '%s' "$1" | cut -c1-2)/$(printf '%s' "$1" | cut -c3-4)/$1"
}

# Checksum publicado de $1@$2; vazio se ausente.
crate_checksum() {
  crate_found=$(crate_entries "$1") || return 1
  printf '%s' "$crate_found" | jq -r --arg v "$2" 'select(.vers == $v) | .cksum'
}

npm_packument() {
  registry_get "$npm_registry/$(printf '%s' "$1" | sed 's|/|%2f|')"
}

# dist.integrity publicado de $1@$2; vazio se ausente.
npm_integrity() {
  npm_found=$(npm_packument "$1") || return 1
  printf '%s' "$npm_found" | jq -r --arg v "$2" '.versions[$v].dist.integrity // empty'
}

tarball_integrity() {
  printf 'sha512-%s' "$(sha512sum "$1" | cut -d' ' -f1 | xxd -r -p | base64 | tr -d '\r\n')"
}

# Repete `$2 $3 $4` até imprimir algo ou passar o instante $1 (epoch). Os
# registros aceitam o upload minutos antes de exibi-lo.
wait_published() {
  while :; do
    if wait_value=$("$2" "$3" "$4") && test -n "$wait_value"; then printf '%s' "$wait_value"; return 0; fi
    test "$(date +%s)" -lt "$1" || { echo "not visible in the registry in time: $3@$4" >&2; return 1; }
    echo "waiting for $3@$4" >&2
    sleep "${REGISTRY_WAIT_INTERVAL-15}"
  done
}
