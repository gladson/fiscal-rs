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

## Links

- Projeto no GitHub: <https://github.com/gladson/fiscal-rs>
- Mesma biblioteca para Rust: [`fiscalbr`](https://crates.io/crates/fiscalbr)

## License

MIT License — see [LICENSE](https://github.com/gladson/fiscal-rs/blob/master/LICENSE).

Copyright (c) 2026 Gladson Brito
