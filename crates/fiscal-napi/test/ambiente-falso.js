'use strict'
// Ambiente Nacional falso: servidor HTTPS local que exige certificado de cliente.
// Os certificados são criados a cada execução, com o openssl do sistema.
const { execFileSync } = require('node:child_process')
const fs = require('node:fs')
const https = require('node:https')
const os = require('node:os')
const path = require('node:path')

const SENHA = 'senha-de-teste'
const CONFIG = `
[req]
distinguished_name = nome
prompt = no
[nome]
CN = Teste
[ca]
basicConstraints = critical, CA:true
keyUsage = critical, keyCertSign, digitalSignature
subjectKeyIdentifier = hash
[servidor]
basicConstraints = CA:false
keyUsage = critical, digitalSignature, keyEncipherment
extendedKeyUsage = serverAuth
subjectAltName = DNS:localhost
authorityKeyIdentifier = keyid
[cliente]
basicConstraints = CA:false
keyUsage = critical, digitalSignature
extendedKeyUsage = clientAuth
authorityKeyIdentifier = keyid
`

/** Cria uma CA, o certificado do servidor e o PFX da concessionária fictícia. */
function criarCertificados() {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'nfse-via-'))
  const em = (nome) => path.join(dir, nome)
  const openssl = (...args) => execFileSync('openssl', args, { cwd: dir, stdio: 'pipe' })
  try {
    fs.writeFileSync(em('config'), CONFIG)
    const chave = ['-newkey', 'rsa:2048', '-nodes', '-config', 'config']
    openssl('req', '-x509', ...chave, '-subj', '/CN=CA de teste', '-extensions', 'ca',
      '-days', '30', '-keyout', 'ca.key', '-out', 'ca.pem')
    for (const [i, nome] of ['servidor', 'cliente'].entries()) {
      openssl('req', '-new', ...chave, '-subj', `/CN=${nome}`, '-keyout', `${nome}.key`, '-out', `${nome}.csr`)
      openssl('x509', '-req', '-in', `${nome}.csr`, '-CA', 'ca.pem', '-CAkey', 'ca.key', '-set_serial', `${i + 2}`,
        '-days', '30', '-sha256', '-extfile', 'config', '-extensions', nome, '-out', `${nome}.pem`)
    }
    openssl('pkcs12', '-export', '-inkey', 'cliente.key', '-in', 'cliente.pem', '-passout', `pass:${SENHA}`, '-out', 'cliente.pfx')
    const ler = (nome) => fs.readFileSync(em(nome), 'utf8')
    return {
      ca: ler('ca.pem'),
      servidor: { key: ler('servidor.key'), cert: ler('servidor.pem') },
      pfx: fs.readFileSync(em('cliente.pfx')),
      senha: SENHA,
    }
  } finally {
    fs.rmSync(dir, { recursive: true, force: true })
  }
}

/**
 * Sobe o servidor. `responder(pedido)` devolve `[status, corpo]`, ou `null` para
 * ler o pedido e nunca responder.
 */
async function subir(certificados, responder) {
  const pedidos = []
  const servidor = https.createServer(
    { ...certificados.servidor, ca: certificados.ca, requestCert: true, rejectUnauthorized: true },
    (req, res) => {
      const partes = []
      req.on('data', (parte) => partes.push(parte))
      req.on('end', () => {
        const corpo = Buffer.concat(partes).toString('utf8')
        let corpoJson = corpo
        if (corpo) {
          try {
            corpoJson = JSON.parse(corpo)
          } catch {
            corpoJson = corpo
          }
        }
        const pedido = {
          metodo: req.method,
          rota: req.url,
          headers: req.headers,
          corpo: corpoJson,
          corpoBruto: corpo,
          cliente: req.socket.getPeerCertificate().subject.CN,
        }
        pedidos.push(pedido)
        const resposta = responder(pedido)
        if (!resposta) return
        const contentType = resposta[2] ?? (Buffer.isBuffer(resposta[1]) ? 'application/pdf' : 'application/json')
        res.writeHead(resposta[0], { 'Content-Type': contentType })
        res.end(
          Buffer.isBuffer(resposta[1]) || typeof resposta[1] === 'string'
            ? resposta[1]
            : JSON.stringify(resposta[1]),
        )
      })
    },
  )
  // Conexão recusada no TLS é parte dos testes.
  servidor.on('tlsClientError', () => {})
  await new Promise((pronto) => servidor.listen(0, '127.0.0.1', pronto))
  return {
    url: `https://localhost:${servidor.address().port}`,
    pedidos,
    parar: () => {
      servidor.closeAllConnections()
      return new Promise((pronto) => servidor.close(pronto))
    },
  }
}

module.exports = { criarCertificados, subir }
