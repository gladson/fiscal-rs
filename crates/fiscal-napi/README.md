# @immensa3g/fiscalbr

Biblioteca para Node.js que monta, assina e transmite documentos fiscais
eletrônicos brasileiros: **NF-e** (modelo 55) e **NFC-e** (modelo 65).

## O que ela faz

- **Monta o XML** no leiaute 4.00 a partir de um objeto JavaScript, com a chave
  de acesso de 44 dígitos e os grupos de impostos.
- **Assina o XML** com o certificado digital A1 (arquivo `.pfx`/`.p12`).
- **Conversa com a SEFAZ**: autorização, consulta, cancelamento, carta de
  correção, inutilização, manifestação e distribuição de documentos.
- **Apoia a rotina de emissão**: contingência, QR Code da NFC-e, junção do
  protocolo de autorização e conversão de TXT para XML.

## Como funciona

O núcleo é escrito em Rust e roda dentro do Node.js como um módulo nativo já
compilado, então você não precisa ter Rust nem compilador instalado. Os tipos
TypeScript vêm no pacote.

O binário de cada plataforma fica em um pacote opcional separado, e o npm baixa
automaticamente só o da sua máquina. Plataformas suportadas hoje:

| Plataforma | Pacote instalado automaticamente |
|------------|----------------------------------|
| Linux x64 (glibc) | `@immensa3g/fiscalbr-linux-x64-gnu` |
| Linux ARM64 (glibc) | `@immensa3g/fiscalbr-linux-arm64-gnu` |
| Windows x64 | `@immensa3g/fiscalbr-win32-x64-msvc` |

Ainda não há binário para macOS nem para Alpine Linux (musl). Não instale com
`--omit=optional`: sem o pacote da plataforma, a biblioteca não carrega.

## Instalação

```bash
npm install @immensa3g/fiscalbr
```

## Exemplo: montar uma NF-e

Valores em dinheiro são inteiros em centavos: `10000` é R$ 100,00.

```js
import { buildInvoice } from '@immensa3g/fiscalbr'

const nota = {
  model: 'nfe', // ou 'nfce'
  environment: 'homologation', // ou 'production'
  series: 1,
  number: 1,
  operationNature: 'VENDA',
  issuer: {
    taxId: '12345678000195',
    stateTaxId: '123456789012',
    companyName: 'Minha Empresa Ltda',
    taxRegime: 'simplesNacional',
    stateCode: 'SP',
    cityCode: '3550308',
    cityName: 'Sao Paulo',
    street: 'Rua Principal',
    streetNumber: '100',
    district: 'Centro',
    zipCode: '01001000',
  },
  recipient: {
    taxId: '12345678909',
    name: 'Maria da Silva',
    street: 'Rua das Flores',
    streetNumber: '200',
    district: 'Centro',
    cityCode: '3550308',
    cityName: 'Sao Paulo',
    stateCode: 'SP',
    zipCode: '01002000',
  },
  items: [
    {
      itemNumber: 1,
      productCode: '001',
      description: 'Produto de teste',
      ncm: '18069000',
      cfop: '5102',
      unitOfMeasure: 'UN',
      quantity: 1,
      unitPrice: 10000,
      totalPrice: 10000,
      icmsCst: '102', // CSOSN (Simples Nacional)
      icmsRate: 0,
      icmsAmount: 0,
      pisCst: '99',
      cofinsCst: '99',
    },
  ],
  payments: [{ method: '01', amount: 10000 }], // 01 = dinheiro
}

const { xml, accessKey } = buildInvoice(nota)

console.log('Chave de acesso:', accessKey)
console.log(xml)
```

Em CommonJS, troque o `import` por
`const { buildInvoice } = require('@immensa3g/fiscalbr')`.

## Exemplo: assinar e transmitir

Usando o mesmo objeto `nota`:

```js
import { readFileSync } from 'node:fs'
import { buildAndSignInvoice, loadCertificate, SefazClient } from '@immensa3g/fiscalbr'

const pfx = readFileSync('certificado.pfx')
const senha = process.env.CERTIFICADO_SENHA

const { privateKey, certificate } = loadCertificate(pfx, senha)
const { signedXml } = buildAndSignInvoice(nota, privateKey, certificate)

const sefaz = new SefazClient(pfx, senha)
const resposta = await sefaz.authorize('SP', 'homologation', signedXml, '1')

console.log(resposta.statusCode, resposta.statusMessage)
```

Em caso de erro (dados inválidos, senha errada, falha de rede), as funções lançam
um `Error` com a descrição do problema.

Comece sempre em homologação (`environment: 'homologation'`): as notas emitidas
nesse ambiente não têm valor fiscal. Os códigos de imposto dos exemplos são
ilustrativos; os corretos dependem da sua operação.

## NFS-e Via (experimental)

A NFS-e Via é a nota de serviço das concessionárias de rodovia (pedágio), leiaute
**1.01**.

> **Experimental.** Nada foi validado no Ambiente Nacional, nem em produção nem em
> produção restrita. As rotas e os campos da API REST ainda precisam ser confirmados no
> Swagger. Não use em produção; estas funções podem mudar em qualquer versão. O pacote
> não trata da NFS-e Nacional.

```js
import { readFileSync } from 'node:fs'
import { buildNfseViaXml, calcularNfseVia, signNfseViaXmlWithAlgorithm } from '@immensa3g/fiscalbr'
import { loadCertificate, NfseViaClient } from '@immensa3g/fiscalbr'

const pfx = readFileSync('concessionaria.pfx')
const senha = process.env.CERTIFICADO_SENHA
const { privateKey, certificate } = loadCertificate(pfx, senha)

const dhCompet = '2026-12-27T10:00:00-03:00'
const nota = {
  tpAmb: '2', // 1 produção, 2 homologação
  verAplic: 'meu-sistema-1.0',
  cStat: '100',
  dhEmi: '2026-12-27T10:05:00-03:00',
  dhCompet,
  fornec: { cnpj: '11222333000181', cMun: '3106200' },
  serv: {
    cLocOper: '0000100',
    xLocOper: 'TRECHO DE TESTE',
    cPracaEmi: '0000001',
    xPracaEmi: 'PRACA DE TESTE',
    kmPracaEmi: 10500000, // km 10,5, em milionésimos
    cLocEmi: '3106200',
    xLocEmi: 'BELO HORIZONTE',
    nNfseVia: 1,
    serie: '001',
    explVia: {
      categVeic: '01',
      sentido: 90,
      placa: 'ABC1D23',
      codAcessoPed: 'ACESSO00000000001',
      modPassagem: '1',
      codContrato: '0001',
    },
  },
  // Dinheiro em centavos; 175 é 1,75%.
  valores: calcularNfseVia({ vServ: 3000, modPagamento: '1', pAliqIssqn: 175 }, dhCompet),
}

const { xml, chave } = buildNfseViaXml(nota, 1, 1234567)
const assinado = signNfseViaXmlWithAlgorithm(xml, privateKey, certificate, 'sha1')

const cliente = new NfseViaClient(pfx, senha, { ambiente: '2' })
const { protocolo } = await cliente.enviarNota(chave, assinado)
const { situacao } = await cliente.consultarProtocolo(protocolo)
```

- Ter protocolo significa que o documento foi recebido, não que foi autorizado. Só a
  situação `validado` confirma a nota ou o evento.
- Nenhum envio é repetido sozinho. Se o erro tiver `code` igual a `ENVIO_INCERTO`, o
  documento pode ter chegado: consulte pelo `identificador` do erro antes de reenviar.
- Os erros de rejeição têm `code` igual a `REJEICAO` e trazem os motivos em
  `notificacoes`.
- Se o Swagger mostrar rotas ou campos diferentes, informe só o que mudou em `contrato`:
  `{ ambiente: '2', contrato: { rotaNota: '/outra/rota' } }`.
- Eventos: `buildNfseViaEventoXml` e `signNfseViaEventoXmlWithAlgorithm` geram e assinam;
  `cancelar` e `substituir` enviam.
- As regras do Anexo IV que o crate para Rust confere localmente ainda não estão
  disponíveis aqui.

## Links

- Projeto no GitHub: <https://github.com/gladson/fiscal-rs>
- Mesma biblioteca para Rust: [`fiscalbr`](https://crates.io/crates/fiscalbr)

## License

MIT No Attribution (MIT-0) — see [LICENSE](https://github.com/gladson/fiscal-rs/blob/master/LICENSE).
