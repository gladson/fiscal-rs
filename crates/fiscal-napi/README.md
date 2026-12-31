# @immensa3g/fiscalbr

Biblioteca para Node.js que monta, assina e transmite documentos fiscais
eletrônicos brasileiros: **NF-e** (modelo 55), **NFC-e** (modelo 65),
**MDF-e** (modelo 58), **NFS-e Nacional** e **NFS-e municipal**.

## O que ela faz

- **Monta o XML** de NF-e/NFC-e 4.00 a partir de um objeto JavaScript, com chave
  de acesso de 44 dígitos e todos os grupos de impostos.
- **Assina e verifica o XML** com o certificado digital A1 (`.pfx`/`.p12`), C14N e
  `verifyXmlSignature`.
- **Conversa com a SEFAZ**: autorização, consulta, cancelamento, carta de
  correção, inutilização, manifestação e distribuição de documentos.
- **MDF-e 3.00 completo**: grupos 3.00, emitente CPF, QR Code, 7 eventos oficiais e
  `MdfeClient` para os 6 serviços da SVRS (**experimental**, sem teste em servidor real).
- **Calcula, classifica e confere IBS, CBS e Imposto Seletivo** da reforma tributária,
  incluindo monofasia, Anexos NCM/NBS, `cIndOp` e `CffClient` mTLS com cache diário
  de 24h (**experimental**).
- **NFS-e Nacional 1.02 e NFS-e Via** (**experimental**): emissão, consultas, eventos,
  download de DANFSE (`obterDanfse`), parâmetros municipais (6 rotas), ADN e parsers
  `parseNfseNacionalXml` / `parseNfseNacionalEventoXml`.
- **NFS-e municipal**: `NfseMunicipalClient` com catálogo IBGE, motor ABRASF `1.00–2.04`
  e provedores Tiers 1, 2 e 3.
- **Gera o PDF** do DANFE (A4 clássico e RTC), DANFCE (80/58 mm e A4), DAMDFE e DANFSE.
- **Lê arquivos INI** de NF-e/NFC-e, MDF-e, NFS-e e eventos, além de **ler XML** de
  NF-e, NFC-e e MDF-e (`parseNfeXml`, `parseMdfeXml`).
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
O binding N-API não altera o MSRV do núcleo Rust (`1.88`); requisitos de compilação e
artefatos publicados são matrizes distintas.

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

Em TypeScript, declare `const nota: InvoiceBuildData = { ... }`. O editor mostra a descrição
de cada campo e a tag do XML que ele preenche, e o compilador acusa nome ou valor errado.

## Faturamento direto de veículo novo

Por padrão, o `vNF` soma o ICMS-ST também no faturamento direto (`veicProd.tpOp` igual a
`'2'`). Para seguir a exceção 1 da regra W16-10, informe `faturamentoDiretoSemSt: true` na
nota: `vST`, `vFCPST`, `vICMSMonoReten` e `vIPIDevol` continuam no XML, mas ficam fora do
`vNF`. A exceção vale para a nota toda se um item tiver `tpOp` `'2'`. Confira também os
pagamentos e a cobrança, que a biblioteca não ajusta.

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

## PDF, leitura e assinatura

As funções de PDF recebem o XML, de preferência o autorizado, e devolvem um `Buffer`:

```js
import { readFileSync, writeFileSync } from 'node:fs'
import { gerarDanfePdf, gerarDanfcePdf, gerarDamdfePdf, gerarDanfsePdf } from '@immensa3g/fiscalbr'

const logo = readFileSync('logo.png') // PNG ou JPEG
writeFileSync('danfe.pdf', gerarDanfePdf(xmlNfe, { logo, orientacao: 'paisagem' }))
writeFileSync('danfce.pdf', gerarDanfcePdf(xmlNfce, { papel: '58mm' }))
writeFileSync('damdfe.pdf', gerarDamdfePdf(xmlMdfe, { encerrado: true }))
writeFileSync('danfse.pdf', gerarDanfsePdf(xmlNfse))
```

O DANFE usa o modelo da reforma (NT 2026.010) se a nota tem IBS, CBS ou Imposto Seletivo ou foi
emitida a partir de 01/12/2026. `modelo: 'classico'` ou `'rtc'` fixa a escolha. O DANFSe lê a NFS-e
Nacional, a municipal no padrão ABRASF e a de São Paulo.

```js
import { parseNfeXml, parseMdfeXml, verifyXmlSignature } from '@immensa3g/fiscalbr'

const { invoice, accessKey, protocol } = parseNfeXml(xmlNfe) // invoice serve em buildInvoice
const { mdfe } = parseMdfeXml(xmlMdfe) // mdfe serve em buildMdfeXml
const { signatures } = verifyXmlSignature(xmlNfe)
```

`verifyXmlSignature` lança erro se o conteúdo mudou depois de assinado. Ela **não valida o
certificado**: a cadeia até a ICP-Brasil, a revogação, a validade e o titular ficam por sua conta.

Os erros têm `code`, como `'XML_INVALIDO'`, `'ENTRADA_INVALIDA'`, `'LOGO_INVALIDO'` ou
`'ASSINATURA_INVALIDA'`, e, se o problema é de um campo, o nome em `campo`.

## Reforma tributária: IBS e CBS

Os grupos da reforma só saem com `schemaVersion: 'pL010'`. Sem ele, o XML continua igual e os
campos abaixo são ignorados.

```js
import { buildInvoice, calcularIbsCbs, conferirNfe } from '@immensa3g/fiscalbr'

// Data de emissão e, por item, CST, cClassTrib e base de cálculo em centavos.
const { itens, total } = calcularIbsCbs('2027-03-01', [
  { cst: '000', cClassTrib: '000001', base: 10000 },
])

const notaDaReforma = {
  ...nota,
  schemaVersion: 'pL010',
  issuedAt: '2027-03-01T10:00:00-03:00',
  calculationMethod: 'rtcByDate',
  // Emitente do regime normal; o do Simples Nacional usa cAtivSn e gTribSn.
  issuer: { ...nota.issuer, taxRegime: 'normal' },
  items: nota.items.map((item, i) => ({ ...item, icmsCst: '41', ibsCbs: itens[i] })),
  ibsCbsTot: total,
}

for (const d of conferirNfe(notaDaReforma, true)) {
  console.log(d.item, d.regra, d.rejeicao, d.motivo)
}
const { xml } = buildInvoice(notaDaReforma)
```

> **Experimental.** `calcularIbsCbs`, `calcularIbsCbsComContexto`, `calcularBaseNfeIbsCbs`,
> `calcularMonofasia`, `calcularImpostoSeletivo`, `classificarIbsCbs`, `consultarAnexosNcmNbs`,
> `consultarIndicadorOperacao`, `CffClient`, `conferirNfe` e `conferirNfse` podem mudar em
> qualquer versão. Uma lista vazia de divergências não garante a autorização da nota, e o
> `CffClient` ainda não foi testado com certificado real na SVRS.

- `calcularIbsCbs` e `calcularIbsCbsComContexto` cobrem alíquotas de 2026–2028, redução,
  diferimento, crédito presumido, tributação regular e compra governamental; `calcularMonofasia`
  e `calcularImpostoSeletivo` tratam regimes monofásico e seletivo.
- `classificarIbsCbs`, `consultarAnexosNcmNbs`, `consultarIndicadorOperacao` e
  `consultarCreditoPresumido` consultam as tabelas embarcadas (sem rede e sem ponto flutuante).
  Para baixar atualizações da API SVRS CFF via mTLS com cache diário de 24h, use `CffClient`
  (`consultarClassTrib`, `consultarCredPresumido`, `consultarAnexos` e `consultarIndOper`).
- `calculationMethod: 'rtcByDate'` soma IBS, CBS e IS a `vItem` e `vNFTot` só a partir do
  início da cobrança. Os outros métodos não cumprem as regras VB01-10, VB01-20 e W60-10, que
  ainda vão entrar em vigor. `conferirNfe(nota, true)` confere as três.
- `rejeicao` falta quando a nota técnica orienta sem publicar um código. Nesse caso, `regra`
  pode ser um identificador da biblioteca, como `'fiscalbr:cAtivSN'`.
- `conferirNfse(xml)` lê a NFS-e nacional 1.02 devolvida e confere o IBS e a CBS. **Não valida
  a assinatura** nem o esquema e não consulta o Sistema Nacional.

### MEI

Com `issuer.taxRegime` igual a `'mei'`, a nota sai com `CRT` 4. Informe em `icmsCst` um CSOSN
que o MEI pode usar: 102, 300, 400 ou 900 na NF-e, e 102 ou 300 na NFC-e.

O MEI não informa IBS e CBS. `buildInvoice` lança um erro se a nota tiver `ibsCbs` ou
`ibsCbsTot`, exceto em devolução e em retorno por recusa, que espelham a nota de origem. Deixe
também `tpRegimeIbsCbs` e `cAtivSn` de fora. `conferirNfe` confere isso, o CSOSN e o CFOP.

### Campos da NF-e e da NFC-e

Todos são opcionais. A coluna "Onde" diz em que objeto da nota o campo vai.

| Campo | Onde | Tag do XML |
|---|---|---|
| `tpNfDebito`, `tpNfCredito` | nota | `tpNFDebito`, `tpNFCredito` |
| `cIndOp` | nota | `cIndOp` |
| `compraGov` | nota | `gCompraGov` |
| `pgtoVinc` | nota | `gPgtoVinc` |
| `ibsCbsTot`, `isTot` | nota | `IBSCBSTot`, `ISTot` |
| `tpRegimeIbsCbs` | `issuer` | `tpRegimeIBSCBS` |
| `isufEmit` | `issuer` | `ISUFEmit` |
| `idAdicional` | `issuer`, `recipient` | `gIdentificacaoAdicional` |
| `cIndOpCn` | `issuer` | `gContranotaPR` |
| `cCibObra` | `recipient` | `cCIBObra` |
| `ibsCbs`, `isData` | item | `IBSCBS`, `IS` |
| `ibsCbs.gTribSn` | item | `gTribSN` |
| `nDpi` | item | `nDPI` |
| `valorLiquido` | item | `vUnComLiq`, `vProdLiq` e o total `vProdLiqTot` |
| `cAtivSn` | item | `cAtivSN` |
| `identProd` | item | `identProd` |
| `vIcmsPrevisto` | item | `ICMSPrevistoPagtoAntecip` |
| `dfeReferenciado`, `dfeReferenciados` | item | `DFeReferenciado`, com `indRefPerda` |
| `pagAntecipado` | item | `gPagAntecipado` |
| `soIbsCbs` | item | tira ICMS, PIS e COFINS do item |

O grupo `infPAA` depende do `Id` da nota, então entra depois: chame `addInfPaa(xml, dados)`
entre `buildInvoice` e a assinatura.

## MDF-e 3.00

Geração de XML 3.00 (com emitente CNPJ ou CPF e os quatro modais), QR Code (`putMdfeQrCode`),
assinatura (`signMdfeXmlWithAlgorithm`), os 7 eventos oficiais (`buildMdfeCancelamentoXml`,
`buildMdfeEncerramentoXml`, `buildMdfeInclusaoCondutorXml`, `buildMdfeInclusaoDfeXml`,
`buildMdfePagamentoOperacaoXml`, `buildMdfeConfirmacaoServicoXml`,
`buildMdfeAlteracaoPagamentoXml`), leitura (`parseMdfeXml`) e cliente SVRS assíncrono
(`MdfeClient`, com os 6 serviços: recepção síncrona, eventos, consulta, status, não encerrados e
distribuição DF-e).

> **Experimental (transmissão SVRS).** O cliente `MdfeClient` ainda não foi testado com
> certificado real contra o ambiente SVRS; comece sempre em homologação.

## NFS-e Nacional (experimental)

Gera a DPS e os eventos no leiaute **1.02**, lê retornos `<NFSe>`/`<evento>` e fala com a Sefin
Nacional e com o Ambiente de Dados Nacional (ADN).

> **Experimental.** Nada foi enviado aos servidores do governo. As rotas vêm dos manuais
> públicos, mas a maior parte dos campos do JSON vem de cópias **não oficiais** do Swagger e
> ainda precisa ser confirmada. Não use em produção; estas funções podem mudar em qualquer
> versão.

```js
import { readFileSync } from 'node:fs'
import { buildNfseNacionalDpsXml, signNfseNacionalDpsXmlWithAlgorithm } from '@immensa3g/fiscalbr'
import { loadCertificate, NfseNacionalClient } from '@immensa3g/fiscalbr'

const pfx = readFileSync('prestador.pfx')
const senha = process.env.CERTIFICADO_SENHA
const { privateKey, certificate } = loadCertificate(pfx, senha)

const dps = {
  ide: {
    tpAmb: '2', // 1 produção, 2 homologação
    dhEmi: '2026-12-20T10:00:00-03:00',
    verAplic: 'meu-sistema-1.0',
    serie: '1',
    nDps: 1,
    dCompet: '2026-12-20',
    tpEmit: '1',
    finNfse: '0',
    cLocEmi: '3550308',
  },
  prest: { doc: { cnpj: '12345678000190' }, regTrib: { opSimpNac: '1', regEspTrib: '0' } },
  indDest: '0',
  serv: { cLocPrestacao: '3550308', cTribNac: '010101', xDescServ: 'Serviço de teste' },
  // Aqui dinheiro e percentual são texto: '100.00' é R$ 100,00.
  valores: {
    vServ: '100.00',
    trib: { tribMun: { tribIssqn: '1', tpRetIssqn: '1', pAliq: '5.00' }, indTotTrib: '0' },
  },
}

// Guarde o id antes de enviar.
const { xml, id } = buildNfseNacionalDpsXml(dps)
const assinada = signNfseNacionalDpsXmlWithAlgorithm(xml, privateKey, certificate, 'sha1')

const sefin = new NfseNacionalClient(pfx, senha, { ambiente: '2' })
try {
  const nota = await sefin.emitirDps(assinada)
  console.log(nota.chave, nota.xml)
} catch (erro) {
  if (erro.code !== 'ENVIO_INCERTO') throw erro
  // A DPS pode ter chegado: consulte antes de reenviar.
  console.log(await sefin.consultarDps(id))
}
```

| Classe | Métodos |
|---|---|
| `NfseNacionalClient` | `emitirDps`, `consultarNfse`, `consultarDps`, `dpsGerouNfse`, `registrarEvento`, `consultarEvento`, `obterDanfse`, `consultarParametros` |
| `NfseAdnClient` | `distribuirDfe`, `eventosDaNfse`, `primeiroNsu` |

- `obterDanfse(chave)` baixa o PDF oficial do DANFSE como `Buffer`; `consultarParametros(cMun, consulta)`
  consulta as 6 rotas de parâmetros municipais (convênio, alíquota, histórico, regimes especiais,
  retenções e benefícios).
- `parseNfseNacionalXml(xml)` e `parseNfseNacionalEventoXml(xml)` extraem os campos estruturados
  de `<NFSe>` e `<evento>` sem ponto flutuante.

- Dinheiro e percentual são **texto** com duas casas, diferente da NF-e e da NFS-e Via. Um
  número é recusado.
- Nenhum envio é repetido sozinho. O erro `ENVIO_INCERTO` traz o `identificador` para
  consultar.
- O erro `REJEICAO` traz os motivos em `mensagens` e a resposta completa em `resposta`.
- As consultas devolvem `null` só quando o servidor informa que o documento não existe.
- Para cancelar, use `buildNfseNacionalEventoXml`,
  `signNfseNacionalEventoXmlWithAlgorithm` e `registrarEvento`. Confirmação, rejeição e
  solicitação de análise fiscal seguem o mesmo caminho.
- Para substituir, informe a nota anterior no segundo parâmetro de
  `buildNfseNacionalDpsXml`. O próprio sistema cancela a anterior.
- Depois da emissão, `conferirNfse(nota.xml)` confere o IBS e a CBS.
- Se o Swagger mostrar rotas ou campos diferentes, informe só o que mudou em `contrato`:
  `{ ambiente: '2', contrato: { rotaEmissao: '/outra/rota' } }`.
- Na produção, o endereço padrão da Sefin é o do leiaute 1.02. O portal não diz qual leiaute
  a produção restrita aceita.
- Os manuais lidos não dizem se a assinatura deve usar `'sha1'` ou `'sha256'`.

## NFS-e Via (experimental)

A NFS-e Via é a nota de serviço das concessionárias de rodovia (pedágio), leiaute
**1.01**.

> **Experimental.** Nada foi validado no Ambiente Nacional, nem em produção nem em
> produção restrita. As rotas e os campos da API REST ainda precisam ser confirmados no
> Swagger. Não use em produção; estas funções podem mudar em qualquer versão.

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

## NFS-e municipal (`NfseMunicipalClient`)

`NfseMunicipalClient` expõe catálogo IBGE, motor ABRASF `1.00–2.04` e provedores Tiers 1, 2 e 3:

- **Tier 1:** `SAOPAULO`, `ISSNet`, `Giss`, `DSF`, `WebISS` e `Simpliss`;
- **Tier 2:** `Fiorilli`, `Betha`, `Pronim` (e `Pronim 2.02`), `EloTech`, `Tributus` e `Sintese`;
- **Tier 3:** `IPM`, `EL`, `ISSSalvador` e `GINFES`.

Se o município não está no catálogo, informe `provedor` e `endpointOverride`:

```js
import { NfseMunicipalClient } from '@immensa3g/fiscalbr'

const cliente = new NfseMunicipalClient(pfx, senha, {
  codigoMunicipio, // código IBGE
  ambiente: '1',
  cnpj,
  inscricaoMunicipal,
  provedor: 'Fiorilli',
  endpointOverride: 'https://endereco-da-prefeitura/IssWebWS',
  credenciais: { usuario, senha: senhaDoWebservice },
})
const { status, numeroNfse, motivo } = await cliente.emitir(input)
```

> **Experimental em perfis não validados.** Os provedores foram construídos a partir de WSDLs,
> XSDs e manuais públicos, mas grande parte deles ainda não foi testada contra servidores reais
> das prefeituras.

- **Tributus e Sintese**: o perfil ABRASF 2.04 **não foi confirmado com o provedor**, que não publica
  documentação técnica.
- **EloTech**: as mensagens **não são assinadas**. Onde a prefeitura exigir a assinatura "OASIS"
  (WS-Security), a emissão não funciona. A emissão é só por lote: use `emitirLote` com um RPS.
- **Proteções de homologação**: `Betha` (qualquer operação em homologação), `IPM` (cancelamento em
  homologação) e `SAOPAULO` (cancelamento em homologação) exigem `endpointOverride` explícito
  porque compartilham endereço com a produção.
- **Pronim**: o padrão é a ABRASF 2.03; para município na 2.02, use `provedor: 'Pronim 2.02'`.
- **ISSSalvador**: o cancelamento via webservice é desabilitado pela prefeitura (`cancelar` retorna
  não implementado).

## Leitura de arquivos INI

Para sistemas que já exportam documentos em INI. Cada função recebe o texto do arquivo e
devolve o mesmo objeto que o montador do documento recebe:

| Documento | Objeto | XML sem assinatura |
|-----------|--------|--------------------|
| NF-e e NFC-e | `parseNfeIni` → `buildInvoice` | `nfeIniToXml` |
| Eventos da NF-e | `parseNfeEventoIni` | |
| MDF-e | `parseMdfeIni` → `buildMdfeXml` | `mdfeIniToXml` |
| Eventos do MDF-e | `parseMdfeEventoIni` → `buildMdfeEventXml` | |
| NFS-e Nacional | `parseNfseNacionalIni` → `buildNfseNacionalDpsXml` | `nfseNacionalIniToXml` |
| NFS-e municipal | `parseNfseMunicipalIni` → `NfseMunicipalClient` | |
| Cancelamento de NFS-e | `parseNfseCancelamentoIni` | |

```js
import { readFileSync } from 'node:fs'
import { nfeIniToXml } from '@immensa3g/fiscalbr'

try {
  const { xml, accessKey } = nfeIniToXml(readFileSync('nota.ini', 'utf8'))
  console.log(accessKey, xml)
} catch (erro) {
  if (erro.code !== 'INI_INVALIDO') throw erro
  // [Produto003].vProd (linha 84): valor decimal inválido
  console.error(erro.message, erro.secao, erro.chave, erro.linha)
}
```

`chave` e `linha` são `null` quando o problema não está em uma chave ou em uma linha, como na
falta de uma seção. As regras do arquivo e o que ainda não é aceito estão no
[README do `fiscalbr-ini`](https://github.com/gladson/fiscal-rs/blob/master/crates/fiscal-ini/README.md).

## Links

- Projeto no GitHub: <https://github.com/gladson/fiscal-rs>
- Mesma biblioteca para Rust: [`fiscalbr`](https://crates.io/crates/fiscalbr)

## License

MIT No Attribution (MIT-0) — see [LICENSE](https://github.com/gladson/fiscal-rs/blob/master/LICENSE).
