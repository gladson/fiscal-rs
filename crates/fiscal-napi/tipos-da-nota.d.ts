/* Tipos da entrada de buildInvoice e buildAndSignInvoice e do resultado de parseNfeXml.
 *
 * O napi copia este arquivo para o começo do index.d.ts. O teste
 * `tests/tipos_da_nota.rs` confere nomes, tipos e obrigatoriedade com os do Rust. */

/** Dados completos da NF-e ou da NFC-e, a entrada de `buildInvoice`. */
export interface InvoiceBuildData {
  /**
   * Leiaute: `'pL009'` (padrão), sem os grupos da reforma, ou `'pL010'`, com eles. No `'pL009'`,
   * os campos da reforma são ignorados.
   */
  schemaVersion?: SchemaVersion
  /** Modelo: `'nfe'` (55) ou `'nfce'` (65). */
  model: InvoiceModel
  /** Série. Padrão: 1. */
  series?: number
  /** Número da nota (`nNF`). Padrão: 1. */
  number?: number
  /** Forma de emissão (`tpEmis`). Padrão: `'normal'`. */
  emissionType?: EmissionType
  /** Ambiente (`tpAmb`): `'production'` ou `'homologation'`. */
  environment: SefazEnvironment
  /**
   * Data e hora de emissão (`dhEmi`) com fuso, por exemplo `'2027-01-04T10:00:00-03:00'`. Padrão:
   * agora, em -03:00.
   */
  issuedAt?: string
  /** Natureza da operação (`natOp`). Padrão: `'VENDA'`. */
  operationNature?: string
  /** Emitente. */
  issuer: IssuerData
  /** Destinatário. Pode faltar na NFC-e. */
  recipient?: RecipientData | null
  /** Itens da nota. */
  items?: InvoiceItemData[]
  /** Pagamentos (`detPag`). */
  payments?: PaymentData[]
  /** Troco (`vTroco`). */
  changeAmount?: Cents | null
  /** Dados de cartão, na mesma ordem de `payments`. */
  paymentCardDetails?: PaymentCardDetail[] | null
  /** Dados da contingência. */
  contingency?: ContingencyData | null
  /** Data e hora de saída ou entrada (`dhSaiEnt`), com fuso. */
  exitAt?: string | null
  /** Tipo de operação (`tpNF`): 0 entrada, 1 saída. */
  operationType?: number | null
  /** Finalidade (`finNFe`): 1 normal, 2 complementar, 3 ajuste, 4 devolução, 5 crédito, 6 débito. */
  purposeCode?: number | null
  /** Destino da operação (`idDest`): `'1'` interna, `'2'` interestadual, `'3'` exterior. */
  destinationIndicator?: string | null
  /** Indicador de intermediador (`indIntermed`). */
  intermediaryIndicator?: string | null
  /** Processo de emissão (`procEmi`). */
  emissionProcess?: string | null
  /** Consumidor final (`indFinal`): `'0'` não, `'1'` sim. */
  consumerType?: string | null
  /** Presença do comprador (`indPres`). */
  buyerPresence?: string | null
  /** Formato do DANFE (`tpImp`). */
  printFormat?: string | null
  /** Versão do aplicativo emissor (`verProc`). */
  verProc?: string | null
  /** Documentos referenciados (`NFref`). */
  references?: ReferenceDoc[] | null
  /** Transporte (`transp`). */
  transport?: TransportData | null
  /** Cobrança (`cobr`). */
  billing?: BillingData | null
  /** Local de retirada (`retirada`). */
  withdrawal?: LocationData | null
  /** Local de entrega (`entrega`). */
  delivery?: LocationData | null
  /** Quem pode baixar o XML (`autXML`). */
  authorizedXml?: AuthorizedXml[] | null
  /** Informações adicionais (`infAdic`). */
  additionalInfo?: AdditionalInfo | null
  /** Intermediador da venda (`infIntermed`). */
  intermediary?: IntermediaryData | null
  /** Tributos federais retidos (`retTrib`). */
  retTrib?: RetTribData | null
  /** Responsável técnico (`infRespTec`). */
  techResponsible?: TechResponsibleData | null
  /** Dados de compra (`compra`). */
  purchase?: PurchaseData | null
  /** Dados de exportação (`exporta`). */
  export?: ExportData | null
  /** Totais do ISSQN (`ISSQNtot`). */
  issqnTot?: IssqnTotData | null
  /** Fornecimento de cana (`cana`). */
  cana?: CanaData | null
  /** Defensivos ou guia de trânsito (`agropecuario`). Só no `'pL010'`. */
  agropecuario?: AgropecuarioData | null
  /** Compra governamental (`gCompraGov`). Só no `'pL010'`. */
  compraGov?: CompraGovData | null
  /**
   * `gPagAntecipado` do cabeçalho, que a regra BC01-10 da NT 2025.002 v1.62 não aceita mais. Use o
   * do item.
   */
  pagAntecipado?: PagAntecipadoData | null
  /** Tipo da nota de débito (`tpNFDebito`), de `'01'` a `'09'`. Só no `'pL010'`. */
  tpNfDebito?: string | null
  /** Tipo da nota de crédito (`tpNFCredito`), de `'01'` a `'06'`. Só no `'pL010'`. */
  tpNfCredito?: string | null
  /** Local da operação de fornecimento (`cIndOp`), 6 dígitos. Só no `'pL010'`. */
  cIndOp?: string | null
  /** Transações de pagamento vinculadas (`gPgtoVinc`), até 99. Só no `'pL010'`. */
  pgtoVinc?: PgtoVincData[]
  /** Total do Imposto Seletivo (`ISTot`). Só no `'pL010'`. */
  isTot?: IsTotData | null
  /** Totais do IBS e da CBS (`IBSCBSTot`). Só no `'pL010'`. */
  ibsCbsTot?: IbsCbsTotData | null
  /** Valor de `vNFTot`, no lugar do calculado. Só no `'pL010'`. */
  vNfTotOverride?: Cents | null
  /** Troca letras acentuadas por letras simples. Padrão: `false`. */
  onlyAscii?: boolean
  /**
   * Como calcular `vItem` e `vNFTot`. Padrão: `'v2'`. Para somar IBS, CBS e IS conforme a data de
   * emissão, use `'rtcByDate'`.
   */
  calculationMethod?: CalculationMethod
  /**
   * No faturamento direto de veículo novo (`veicProd.tpOp` igual a `'2'`), deixa `vST`, `vFCPST`,
   * `vICMSMonoReten` e `vIPIDevol` fora do `vNF`, como na exceção 1 da regra W16-10. Padrão:
   * `false`, que os soma.
   *
   * Basta um item com `tpOp` `'2'` para a nota toda sair sem esses valores no `vNF`. Sem esse
   * item, a opção não faz nada.
   */
  faturamentoDiretoSemSt?: boolean
}

/** Resultado de `buildInvoice`. */
export interface InvoiceXmlResult {
  /** XML da nota, sem assinatura. */
  xml: string
  /** Chave de acesso, com 44 dígitos. */
  accessKey: string
}

/** Provedor de Assinatura e Autorização (`infPAA`, NT 2026.001), a entrada de `addInfPaa`. */
export interface InfPaaData {
  /** CNPJ do provedor (`CNPJPAA`). */
  cnpjPaa: string
  /** `Id` da nota assinado com RSA e SHA-1, em base64 (`SignatureValue`). */
  signatureValue: string
  /** Módulo da chave pública, em base64 (`Modulus`). */
  modulus: string
  /** Expoente da chave pública, em base64 (`Exponent`), em geral `'AQAB'`. */
  exponent: string
}

/** Informações adicionais (`infAdic`). */
export interface AdditionalInfo {
  /** Texto do contribuinte (`infCpl`), impresso no DANFE. */
  taxpayerNote?: string | null
  /** Texto para o Fisco (`infAdFisco`). */
  taxAuthorityNote?: string | null
  /** Observações do contribuinte (`obsCont`). */
  contributorObs?: FieldText[] | null
  /** Observações do Fisco (`obsFisco`). */
  fiscalObs?: FieldText[] | null
  /** Processos referenciados (`procRef`). */
  processRefs?: ProcessRef[] | null
}

/** Guia de trânsito ou lista de defensivos, até 20 (`agropecuario`). */
export type AgropecuarioData =
  | {
    /** Guia de trânsito. */
    guia: AgropecuarioGuiaData
  }
  | {
    /** Defensivos agrícolas. */
    defensivos: AgropecuarioDefensivoData[]
  }

/** Pessoa autorizada a baixar o XML (`autXML`). */
export interface AuthorizedXml {
  /** CNPJ ou CPF, só dígitos. */
  taxId: string
}

/** Cobrança (`cobr`). */
export interface BillingData {
  /** Fatura (`fat`). */
  invoice?: BillingInvoice | null
  /** Duplicatas (`dup`). */
  installments?: Installment[] | null
}

/**
 * Cálculo de `vItem` e `vNFTot` no `'pL010'`.
 *
 * - `'v1'` e `'v2'` calculam o mesmo: `vNFTot` soma IBS, CBS e IS em qualquer data, e `vItem`
 *   nunca soma. A nota com esses tributos descumpre as regras VB01-10, VB01-20 e W60-10 quando
 *   elas entrarem em vigor.
 * - `'rtcByDate'` cumpre as três: os dois campos só somam os tributos a partir do início da
 *   cobrança.
 */
export type CalculationMethod = 'v1' | 'v2' | 'rtcByDate'

/** Fornecimento de cana (`cana`). */
export interface CanaData {
  /** Safra, por exemplo `'2025/2026'`. */
  safra: string
  /** Mês e ano de referência, por exemplo `'03/2026'`. */
  referencia: string
  /** Fornecimentos diários, até 31. */
  forDia: ForDiaData[]
  /** Quantidade total do mês. */
  qTotMes: Cents
  /** Quantidade total dos meses anteriores. */
  qTotAnt: Cents
  /** Quantidade total geral. */
  qTotGer: Cents
  /** Deduções, até 10. */
  deducoes?: DeducData[] | null
  /** Valor dos fornecimentos. */
  vFor: Cents
  /** Valor total das deduções. */
  vTotDed: Cents
  /** Valor líquido dos fornecimentos. */
  vLiqFor: Cents
}

/** Valor em centavos, inteiro: `1050` é R$ 10,50. */
export type Cents = number

/** Compra governamental (`gCompraGov`). */
export interface CompraGovData {
  /** Tipo do ente comprador (`tpEnteGov`). */
  tpEnteGov: string
  /** Percentual de redução da alíquota (`pRedutor`), com 4 casas, por exemplo `'10.0000'`. */
  pRedutor: string
  /** Tipo de operação com o ente (`tpOperGov`). */
  tpOperGov: string
  /** Chaves dos documentos anteriores (`refDFeAnt`), até 99. */
  refDfeAnt?: string[]
}

/** Entrada em contingência. */
export interface ContingencyData {
  /** Modalidade da contingência. */
  contingencyType: ContingencyType
  /** Justificativa (`xJust`), de 15 a 256 caracteres. */
  reason: string
  /** Data e hora da entrada em contingência (`dhCont`), com fuso. */
  at: string
}

/**
 * Forma de emissão (`tpEmis`): `'normal'` 1, `'fsIa'` 2, `'epec'` 4, `'fsDa'` 5, `'svcAn'` 6,
 * `'svcRs'` 7, `'offline'` 9.
 */
export type EmissionType = 'normal' | 'fsIa' | 'epec' | 'fsDa' | 'svcAn' | 'svcRs' | 'offline'

/** Exportação (`exporta`). */
export interface ExportData {
  /** UF de saída do país (`UFSaidaPais`). */
  exitState: string
  /** Local de embarque (`xLocExporta`). */
  exportLocation: string
  /** Local de despacho (`xLocDespacho`). */
  dispatchLocation?: string | null
}

/** Totais do IBS e da CBS (`IBSCBSTot`). Valores em reais, como texto: `'100.00'`. */
export interface IbsCbsTotData {
  /** Base de cálculo total (`vBCIBSCBS`). Vazia, a tag não sai. */
  vBcIbsCbs: string
  /** Diferimento do IBS da UF (`gIBSUF/vDif`). */
  gIbsUfVDif?: string | null
  /** Devolução do IBS da UF (`gIBSUF/vDevTrib`). */
  gIbsUfVDevTrib?: string | null
  /** IBS da UF (`gIBSUF/vIBSUF`). */
  gIbsUfVIbsUf?: string | null
  /** Diferimento do IBS do município (`gIBSMun/vDif`). */
  gIbsMunVDif?: string | null
  /** Devolução do IBS do município (`gIBSMun/vDevTrib`). */
  gIbsMunVDevTrib?: string | null
  /** IBS do município (`gIBSMun/vIBSMun`). */
  gIbsMunVIbsMun?: string | null
  /** IBS total (`gIBS/vIBS`). */
  gIbsVIbs?: string | null
  /** Crédito presumido do IBS (`gIBS/vCredPres`). */
  gIbsVCredPres?: string | null
  /** Crédito presumido do IBS em condição suspensiva (`gIBS/vCredPresCondSus`). */
  gIbsVCredPresCondSus?: string | null
  /** Diferimento da CBS (`gCBS/vDif`). */
  gCbsVDif?: string | null
  /** Devolução da CBS (`gCBS/vDevTrib`). */
  gCbsVDevTrib?: string | null
  /** CBS total (`gCBS/vCBS`). */
  gCbsVCbs?: string | null
  /** Crédito presumido da CBS (`gCBS/vCredPres`). */
  gCbsVCredPres?: string | null
  /** Crédito presumido da CBS em condição suspensiva (`gCBS/vCredPresCondSus`). */
  gCbsVCredPresCondSus?: string | null
  /** IBS monofásico (`gMono/vIBSMono`). */
  gMonoVIbsMono?: string | null
  /** CBS monofásica (`gMono/vCBSMono`). */
  gMonoVCbsMono?: string | null
  /** IBS monofásico sujeito a retenção (`gMono/vIBSMonoReten`). */
  gMonoVIbsMonoReten?: string | null
  /** CBS monofásica sujeita a retenção (`gMono/vCBSMonoReten`). */
  gMonoVCbsMonoReten?: string | null
  /** IBS monofásico retido antes (`gMono/vIBSMonoRet`). */
  gMonoVIbsMonoRet?: string | null
  /** CBS monofásica retida antes (`gMono/vCBSMonoRet`). */
  gMonoVCbsMonoRet?: string | null
  /** IBS estornado (`gEstornoCred/vIBSEstCred`). */
  gEstornoCredVIbsEstCred?: string | null
  /** CBS estornada (`gEstornoCred/vCBSEstCred`). */
  gEstornoCredVCbsEstCred?: string | null
  /** IBS do Simples Nacional (`gTribSN/vIBSSN`), exigido se algum item tem `gTribSn`. */
  gTribSnVIbsSn?: string | null
  /** CBS do Simples Nacional (`gTribSN/vCBSSN`), exigida se algum item tem `gTribSn`. */
  gTribSnVCbsSn?: string | null
}

/** Intermediador da venda (`infIntermed`). */
export interface IntermediaryData {
  /** CNPJ do intermediador. */
  taxId: string
  /** Cadastro do vendedor no intermediador (`idCadIntTran`). */
  idCadIntTran?: string | null
}

/** Item da nota (`det`), com o produto e os tributos. */
export interface InvoiceItemData {
  /** Número do item (`nItem`), a partir de 1. */
  itemNumber: number
  /** Código do produto (`cProd`). */
  productCode: string
  /** Descrição (`xProd`). */
  description: string
  /** Código NCM. */
  ncm: string
  /** Códigos NVE, até 8. */
  nve?: string[]
  /** CFOP, 4 dígitos. */
  cfop: string
  /** Unidade comercial (`uCom`), por exemplo `'UN'`. */
  unitOfMeasure: string
  /** Quantidade comercial (`qCom`). */
  quantity: number
  /** Valor unitário (`vUnCom`). */
  unitPrice: Cents
  /** Valor total do item (`vProd`). */
  totalPrice: Cents
  /** GTIN da unidade comercial (`cEAN`). */
  cEan?: string | null
  /** Código de barras próprio da unidade comercial (`cBarra`). */
  cBarra?: string | null
  /** GTIN da unidade tributável (`cEANTrib`). */
  cEanTrib?: string | null
  /** Código de barras próprio da unidade tributável (`cBarraTrib`). */
  cBarraTrib?: string | null
  /** Unidade tributável (`uTrib`). Padrão: `unitOfMeasure`. */
  taxableUnit?: string | null
  /** Quantidade tributável (`qTrib`). Padrão: `quantity`. */
  taxableQuantity?: number | null
  /** Valor unitário tributável (`vUnTrib`). Padrão: `unitPrice`. */
  taxableUnitPrice?: Cents | null
  /** Código CEST. */
  cest?: string | null
  /** Produção em escala relevante (`indEscala`): `'S'` ou `'N'`. */
  cestIndEscala?: string | null
  /** CNPJ do fabricante (`CNPJFab`). */
  cestCnpjFab?: string | null
  /** Código do benefício fiscal (`cBenef`). */
  cBenef?: string | null
  /**
   * Classificação do crédito presumido do IBS na Zona Franca (`tpCredPresIBSZFM`). Só no
   * `'pL010'`.
   */
  tpCredPresIbsZfm?: string | null
  /** Créditos presumidos de ICMS (`gCred`), até 4. */
  gCred?: GCredData[]
  /** Exceção da TIPI (`EXTIPI`). */
  extipi?: string | null
  /** Número do pedido de compra (`xPed`). */
  xPed?: string | null
  /** Item do pedido de compra (`nItemPed`). */
  nItemPed?: string | null
  /** Número da FCI (`nFCI`). */
  nFci?: string | null
  /** Frete (`vFrete`). */
  vFrete?: Cents | null
  /** Seguro (`vSeg`). */
  vSeg?: Cents | null
  /** Desconto (`vDesc`). */
  vDesc?: Cents | null
  /** Outras despesas (`vOutro`). */
  vOutro?: Cents | null
  /** Origem da mercadoria (`orig`), por exemplo `'0'`. */
  orig?: string | null
  /** CST ou CSOSN do ICMS. */
  icmsCst: string
  /** Alíquota do ICMS (`pICMS`). */
  icmsRate: Rate
  /** Valor do ICMS (`vICMS`). */
  icmsAmount: Cents
  /** Base do ICMS (`vBC`). Padrão: o valor do produto (`vProd`). */
  icmsVBc?: Cents | null
  /** Modalidade da base do ICMS (`modBC`). */
  icmsModBc?: number | null
  /** Redução da base do ICMS (`pRedBC`). */
  icmsRedBc?: Rate | null
  /** Modalidade da base do ICMS-ST (`modBCST`). */
  icmsModBcSt?: number | null
  /** Margem de valor agregado (`pMVAST`). */
  icmsPMvaSt?: Rate | null
  /** Redução da base do ICMS-ST (`pRedBCST`). */
  icmsRedBcSt?: Rate | null
  /** Base do ICMS-ST (`vBCST`). */
  icmsVBcSt?: Cents | null
  /** Alíquota do ICMS-ST (`pICMSST`). */
  icmsPIcmsSt?: Rate | null
  /** Valor do ICMS-ST (`vICMSST`). */
  icmsVIcmsSt?: Cents | null
  /** ICMS desonerado (`vICMSDeson`). */
  icmsVIcmsDeson?: Cents | null
  /** Motivo da desoneração (`motDesICMS`). */
  icmsMotDesIcms?: number | null
  /** Alíquota do FCP (`pFCP`). */
  icmsPFcp?: Rate | null
  /** Valor do FCP (`vFCP`). */
  icmsVFcp?: Cents | null
  /** Base do FCP (`vBCFCP`). */
  icmsVBcFcp?: Cents | null
  /** Alíquota do FCP-ST (`pFCPST`). */
  icmsPFcpSt?: Rate | null
  /** Valor do FCP-ST (`vFCPST`). */
  icmsVFcpSt?: Cents | null
  /** Base do FCP-ST (`vBCFCPST`). */
  icmsVBcFcpSt?: Cents | null
  /** Alíquota de crédito do Simples Nacional (`pCredSN`). */
  icmsPCredSn?: Rate | null
  /** Crédito de ICMS do Simples Nacional (`vCredICMSSN`). */
  icmsVCredIcmsSn?: Cents | null
  /** ICMS próprio do substituto (`vICMSSubstituto`). */
  icmsVIcmsSubstituto?: Cents | null
  /** Se `'1'`, o ICMS desonerado é deduzido do total (`indDeduzDeson`). */
  icmsIndDeduzDeson?: string | null
  /** CST do PIS. */
  pisCst: string
  /** Base do PIS (`vBC`). */
  pisVBc?: Cents | null
  /** Alíquota do PIS (`pPIS`). */
  pisPPis?: Rate4 | null
  /** Valor do PIS (`vPIS`). */
  pisVPis?: Cents | null
  /** Quantidade tributada pelo PIS (`qBCProd`), em décimos de milésimo. */
  pisQBcProd?: number | null
  /** Alíquota do PIS por unidade (`vAliqProd`), em décimos de milésimo de real. */
  pisVAliqProd?: number | null
  /** CST da COFINS. */
  cofinsCst: string
  /** Base da COFINS (`vBC`). */
  cofinsVBc?: Cents | null
  /** Alíquota da COFINS (`pCOFINS`). */
  cofinsPCofins?: Rate4 | null
  /** Valor da COFINS (`vCOFINS`). */
  cofinsVCofins?: Cents | null
  /** Quantidade tributada pela COFINS (`qBCProd`), em décimos de milésimo. */
  cofinsQBcProd?: number | null
  /** Alíquota da COFINS por unidade (`vAliqProd`), em décimos de milésimo de real. */
  cofinsVAliqProd?: number | null
  /** CST do IPI. */
  ipiCst?: string | null
  /** Código de enquadramento do IPI (`cEnq`). */
  ipiCEnq?: string | null
  /** Base do IPI (`vBC`). */
  ipiVBc?: Cents | null
  /** Alíquota do IPI (`pIPI`). */
  ipiPIpi?: Rate | null
  /** Valor do IPI (`vIPI`). */
  ipiVIpi?: Cents | null
  /** Quantidade tributada pelo IPI (`qUnid`), em décimos de milésimo. */
  ipiQUnid?: number | null
  /** Valor do IPI por unidade (`vUnid`), em décimos de milésimo de real. */
  ipiVUnid?: number | null
  /** Base do Imposto de Importação (`vBC`). */
  iiVBc?: Cents | null
  /** Despesas aduaneiras (`vDespAdu`). */
  iiVDespAdu?: Cents | null
  /** Imposto de Importação (`vII`). */
  iiVIi?: Cents | null
  /** IOF (`vIOF`). */
  iiVIof?: Cents | null
  /** Lotes (`rastro`). */
  rastro?: RastroData[] | null
  /** Veículo novo (`veicProd`). */
  veicProd?: VeicProdData | null
  /** Medicamento (`med`). */
  med?: MedData | null
  /** Armas (`arma`). */
  arma?: ArmaData[] | null
  /** Combustível (`comb`). */
  comb?: CombData | null
  /** Número do RECOPI (`nRECOPI`), para papel imune. */
  nRecopi?: string | null
  /** ISSQN do item de serviço, que ocupa o lugar do ICMS. */
  issqn?: IssqnData | null
  /** Informações adicionais do produto (`infAdProd`). */
  infAdProd?: string | null
  /** Observações do item (`obsItem`). */
  obsItem?: ObsItemData | null
  /**
   * Documento referenciado pelo item (`DFeReferenciado`). Para mais de um, use também
   * `dfeReferenciados`.
   */
  dfeReferenciado?: DFeReferenciadoData | null
  /** Declarações de importação (`DI`). */
  di?: DiData[] | null
  /** Dados de exportação do item (`detExport`). */
  detExport?: DetExportData[] | null
  /** Imposto devolvido (`impostoDevol`). */
  impostoDevol?: ImpostoDevolData | null
  /** Se o item entra no total da nota (`indTot`): 1 (padrão) sim, 0 não. */
  indTot?: number | null
  /** Fornecimento de bem móvel usado (`indBemMovelUsado` 1). Só no `'pL010'`. */
  indBemMovelUsado?: boolean | null
  /**
   * Máquina, veículo ou equipamento usado (`indBemMovelUsado` 2 ou 3). `gRedBc` exige este campo.
   * Só no `'pL010'`.
   */
  bemCapitalUsado?: BemCapitalUsado | null
  /** Total aproximado dos tributos (`vTotTrib`). */
  vTotTrib?: Cents | null
  /** Imposto Seletivo (`IS`). Só no `'pL010'`. */
  isData?: IsData | null
  /** IBS e CBS (`IBSCBS`). Só no `'pL010'`. */
  ibsCbs?: IbsCbsData | null
  /** Valor total do item (`vItem`), no lugar do calculado. Só no `'pL010'`. */
  vItem?: Cents | null
  /** PIS-ST (`PISST`). */
  pisSt?: PisStData | null
  /** COFINS-ST (`COFINSST`). */
  cofinsSt?: CofinsStData | null
  /**
   * Número do Demonstrativo de Produto Internado (`nDPI`), 15 dígitos que começam pelo ano. Quando
   * um item o informa, o II da nota não entra em `vII` nem em `vNF` dos totais. Só no `'pL010'`.
   */
  nDpi?: string | null
  /**
   * Valor sem tributos (`vUnComLiq` e `vProdLiq`). Quando um item o informa, o total da nota sai
   * em `vProdLiqTot`. Só no `'pL010'`.
   */
  valorLiquido?: ValorLiquidoData | null
  /** Atividade do Simples Nacional (`cAtivSN`): `'01'` a `'04'` ou `'90'`. Só no `'pL010'`. */
  cAtivSn?: string | null
  /** Identificação do produto (`identProd`). Só no `'pL010'`. */
  identProd?: IdentProdData | null
  /**
   * ICMS previsto no pagamento antecipado (`ICMSPrevistoPagtoAntecip`). Ocupa o lugar do ICMS do
   * item e não entra nos totais. Só no `'pL010'`.
   */
  vIcmsPrevisto?: Cents | null
  /**
   * Deixa ICMS, PIS e COFINS fora do XML e dos totais. As notas de crédito e de débito só de IBS e
   * CBS exigem isso (regra B25-80). O ICMS previsto continua saindo. Só no `'pL010'`.
   */
  soIbsCbs?: boolean
  /**
   * Outros documentos referenciados pelo item, depois do de `dfeReferenciado`, até 99 no total. Só
   * no `'pL010'`.
   */
  dfeReferenciados?: DFeReferenciadoData[]
  /** Notas de pagamento antecipado do item (`gPagAntecipado`), até 99. Só no `'pL010'`. */
  pagAntecipado?: PagAntecipadoData | null
}

/** Modelo do documento: `'nfe'` 55, `'nfce'` 65. */
export type InvoiceModel = 'nfe' | 'nfce'

/** Total do Imposto Seletivo (`ISTot`). */
export interface IsTotData {
  /** Valor total (`vIS`), por exemplo `'5.00'`. */
  vIs: string
}

/** Totais do ISSQN (`ISSQNtot`). Os valores iguais a zero não saem. */
export interface IssqnTotData {
  /** Valor dos serviços (`vServ`). */
  vServ?: Cents | null
  /** Base do ISS (`vBC`). */
  vBc?: Cents | null
  /** Valor do ISS (`vISS`). */
  vIss?: Cents | null
  /** PIS sobre serviços (`vPIS`). */
  vPis?: Cents | null
  /** COFINS sobre serviços (`vCOFINS`). */
  vCofins?: Cents | null
  /** Data da prestação (`dCompet`), em AAAA-MM-DD. */
  dCompet: string
  /** Dedução da base (`vDeducao`). */
  vDeducao?: Cents | null
  /** Outras retenções (`vOutro`). */
  vOutro?: Cents | null
  /** Desconto incondicionado (`vDescIncond`). */
  vDescIncond?: Cents | null
  /** Desconto condicionado (`vDescCond`). */
  vDescCond?: Cents | null
  /** ISS retido (`vISSRet`). */
  vIssRet?: Cents | null
  /** Regime especial de tributação (`cRegTrib`). */
  cRegTrib?: string | null
}

/** Emitente (`emit`). */
export interface IssuerData {
  /** CNPJ ou CPF, só dígitos. */
  taxId: string
  /** Inscrição Estadual (`IE`). */
  stateTaxId: string
  /** Razão social (`xNome`). */
  companyName: string
  /** Nome fantasia (`xFant`). */
  tradeName?: string | null
  /** Regime tributário (`CRT`). */
  taxRegime: TaxRegime
  /** Sigla da UF, por exemplo `'PR'`. */
  stateCode: string
  /** Código IBGE do município (`cMun`). */
  cityCode: IbgeCode
  /** Nome do município (`xMun`). */
  cityName: string
  /** Logradouro (`xLgr`). */
  street: string
  /** Número (`nro`). */
  streetNumber: string
  /** Bairro (`xBairro`). */
  district: string
  /** CEP, 8 dígitos. */
  zipCode: string
  /** Complemento (`xCpl`). */
  addressComplement?: string | null
  /** Telefone (`fone`). */
  phone?: string | null
  /** Inscrição Estadual do substituto tributário (`IEST`). */
  iest?: string | null
  /** Inscrição Municipal (`IM`). */
  im?: string | null
  /** Código CNAE. Só sai com `im`. */
  cnae?: string | null
  /**
   * Regime de apuração do IBS e da CBS (`tpRegimeIBSCBS`), de `'1'` a `'4'`: `'1'` é o optante do
   * Simples que apura IBS e CBS pelo regime regular, e os outros são de quem espera a opção pelo
   * Simples. Só no `'pL010'`.
   */
  tpRegimeIbsCbs?: string | null
  /** Inscrição do emitente na Suframa (`ISUFEmit`), 8 ou 9 dígitos. Só no `'pL010'`. */
  isufEmit?: string | null
  /** CPF ou CNPJ adicional do emitente (`gIdentificacaoAdicional`). Só no `'pL010'`. */
  idAdicional?: string | null
  /**
   * Tipo da contranota de produtor rural (`gContranotaPR/cIndOpCN`), de `'1'` a `'5'`. Só no
   * `'pL010'`.
   */
  cIndOpCn?: string | null
}

/** Local de retirada ou de entrega. */
export interface LocationData {
  /** CNPJ ou CPF, só dígitos. */
  taxId: string
  /** Nome (`xNome`). */
  name?: string | null
  /** Logradouro (`xLgr`). */
  street: string
  /** Número (`nro`). */
  number: string
  /** Complemento (`xCpl`). */
  complement?: string | null
  /** Bairro (`xBairro`). */
  district: string
  /** Código IBGE do município (`cMun`). */
  cityCode: IbgeCode
  /** Nome do município (`xMun`). */
  cityName: string
  /** Sigla da UF. */
  stateCode: string
  /** CEP, 8 dígitos. */
  zipCode?: string | null
  /** Código do país (`cPais`). */
  cPais?: string | null
  /** Nome do país (`xPais`). */
  xPais?: string | null
  /** Telefone (`fone`). */
  fone?: string | null
  /** E-mail (`email`). */
  email?: string | null
  /** Inscrição Estadual (`IE`). */
  ie?: string | null
}

/** Notas de pagamento antecipado (`gPagAntecipado`). */
export interface PagAntecipadoData {
  /** Chaves das notas de pagamento antecipado (`refNFe`). */
  refNfe: string[]
}

/** Dados do cartão (`card`). */
export interface PaymentCardDetail {
  /** Integração do pagamento (`tpIntegra`): `'1'` integrado, `'2'` não integrado. */
  integType?: string | null
  /** CNPJ da credenciadora (`CNPJ`). */
  cardTaxId?: string | null
  /** Bandeira (`tBand`), por exemplo `'01'`. */
  cardBrand?: string | null
  /** Código de autorização (`cAut`). */
  authCode?: string | null
  /** CNPJ de quem recebe (`CNPJReceb`). */
  cnpjReceb?: string | null
  /** Terminal de pagamento (`idTermPag`). */
  idTermPag?: string | null
}

/** Pagamento (`detPag`). */
export interface PaymentData {
  /** Meio de pagamento (`tPag`), por exemplo `'01'` dinheiro ou `'17'` Pix. */
  method: string
  /** Valor pago (`vPag`). */
  amount: Cents
  /** `'0'` à vista ou `'1'` a prazo (`indPag`). */
  indPag?: string | null
  /** Descrição do pagamento (`xPag`). */
  xPag?: string | null
  /** Data do pagamento (`dPag`), em AAAA-MM-DD. */
  dPag?: string | null
  /** CNPJ do estabelecimento onde o pagamento foi feito (`CNPJPag`). */
  cnpjPag?: string | null
  /** UF do estabelecimento onde o pagamento foi feito (`UFPag`). */
  ufPag?: string | null
}

/**
 * Transação de pagamento vinculada à nota (`gPgto` de `gPgtoVinc`, NT 2026.006).  O atributo
 * `nPag` sai da posição na lista, a partir de 1.
 */
export interface PgtoVincData {
  /** Identificador da transação (`idTransacao`), de 2 a 35 caracteres, sem repetir na nota. */
  idTransacao: string
  /** Meio de pagamento (`tpMeioPgto`), 2 dígitos. */
  tpMeioPgto: string
  /** CNPJ de quem recebe (`CNPJReceb`). */
  cnpjReceb: string
  /** Base do CNPJ do prestador de serviço de pagamento (`CNPJBasePSP`). */
  cnpjBasePsp: string
}

/** Dados de compra (`compra`). */
export interface PurchaseData {
  /** Pedido (`xPed`). */
  orderNumber?: string | null
  /** Contrato (`xCont`). */
  contractNumber?: string | null
  /** Nota de empenho (`xNEmp`). */
  purchaseNote?: string | null
}

/** Destinatário (`dest`). */
export interface RecipientData {
  /** CNPJ, CPF ou identificação de estrangeiro. */
  taxId: string
  /** Nome ou razão social (`xNome`). */
  name: string
  /** Sigla da UF. */
  stateCode?: string | null
  /** Inscrição Estadual (`IE`). */
  stateTaxId?: string | null
  /** Logradouro (`xLgr`). */
  street?: string | null
  /** Número (`nro`). */
  streetNumber?: string | null
  /** Bairro (`xBairro`). */
  district?: string | null
  /** Código IBGE do município (`cMun`). */
  cityCode?: IbgeCode | null
  /** Nome do município (`xMun`). */
  cityName?: string | null
  /** CEP, 8 dígitos. */
  zipCode?: string | null
  /** Complemento (`xCpl`). */
  complement?: string | null
  /** Telefone (`fone`). */
  phone?: string | null
  /** E-mail (`email`). */
  email?: string | null
  /** Inscrição na Suframa (`ISUF`). */
  isuf?: string | null
  /** Inscrição Municipal (`IM`). */
  im?: string | null
  /** Situação da IE (`indIEDest`): `'1'` contribuinte, `'2'` isento, `'9'` não contribuinte. */
  indIeDest?: string | null
  /** Código do país (`cPais`). Padrão: `'1058'`. */
  countryCode?: string | null
  /** Nome do país (`xPais`). Padrão: `'Brasil'`. */
  countryName?: string | null
  /** Código da obra no CIB ou no CNO (`cCIBObra`), 12 caracteres. Só no `'pL010'`. */
  cCibObra?: string | null
  /** CPF ou CNPJ adicional do destinatário (`gIdentificacaoAdicional`). Só no `'pL010'`. */
  idAdicional?: string | null
}

/** Documento referenciado (`NFref`). Aqui os campos internos usam `_`, como em `access_key`. */
export type ReferenceDoc =
  | {
    /** NF-e ou NFC-e (`refNFe`). */
    nfe: {
      /** Chave de acesso, 44 dígitos. */
      access_key: string
    }
  }
  | {
    /** NF-e com código numérico zerado (`refNFeSig`). */
    nfeSig: {
      /** Chave de acesso, 44 dígitos. */
      access_key: string
    }
  }
  | {
    /** Nota em papel, modelo 1 ou 1A (`refNF`). */
    nf: {
      /** Código IBGE da UF. */
      state_code: IbgeCode
      /** Ano e mês de emissão, em AAMM. */
      year_month: string
      /** CNPJ ou CPF do emitente. */
      tax_id: string
      /** Modelo do documento. */
      model: string
      /** Série. */
      series: string
      /** Número. */
      number: string
    }
  }
  | {
    /** Nota de produtor rural (`refNFP`). */
    nfp: {
      /** Código IBGE da UF. */
      state_code: IbgeCode
      /** Ano e mês de emissão, em AAMM. */
      year_month: string
      /** CNPJ ou CPF do emitente. */
      tax_id: string
      /** Inscrição Estadual ou `'ISENTO'`. */
      ie: string
      /** Modelo do documento. */
      model: string
      /** Série. */
      series: string
      /** Número. */
      number: string
    }
  }
  | {
    /** CT-e (`refCTe`). */
    cte: {
      /** Chave de acesso, 44 dígitos. */
      access_key: string
    }
  }
  | {
    /** Cupom fiscal (`refECF`). */
    ecf: {
      /** Modelo do documento. */
      model: string
      /** Número do ECF. */
      ecf_number: string
      /** Número do COO. */
      coo_number: string
    }
  }

/** Tributos federais retidos (`retTrib`). */
export interface RetTribData {
  /** PIS retido (`vRetPIS`). */
  vRetPis?: Cents | null
  /** COFINS retida (`vRetCOFINS`). */
  vRetCofins?: Cents | null
  /** CSLL retida (`vRetCSLL`). */
  vRetCsll?: Cents | null
  /** Base do IRRF (`vBCIRRF`). */
  vBcIrrf?: Cents | null
  /** IRRF retido (`vIRRF`). */
  vIrrf?: Cents | null
  /** Base da Previdência (`vBCRetPrev`). */
  vBcRetPrev?: Cents | null
  /** Previdência retida (`vRetPrev`). */
  vRetPrev?: Cents | null
}

/** Leiaute: `'pL009'`, sem os grupos da reforma, ou `'pL010'`, com eles. */
export type SchemaVersion = 'pL009' | 'pL010'

/** Ambiente da SEFAZ. A nota de homologação não tem valor fiscal. */
export type SefazEnvironment = 'production' | 'homologation'

/** Responsável técnico pelo sistema emissor (`infRespTec`). */
export interface TechResponsibleData {
  /** CNPJ da empresa. */
  taxId: string
  /** Contato (`xContato`). */
  contact: string
  /** E-mail (`email`). */
  email: string
  /** Telefone (`fone`). */
  phone?: string | null
  /** CSRT fornecido pela SEFAZ. Com `csrtId`, gera `idCSRT` e `hashCSRT`. */
  csrt?: string | null
  /** Identificador do CSRT (`idCSRT`). */
  csrtId?: string | null
}

/** Transporte (`transp`). */
export interface TransportData {
  /** Modalidade do frete (`modFrete`), de `'0'` a `'9'`; `'9'` é sem frete. */
  freightMode: string
  /** Transportadora (`transporta`). */
  carrier?: CarrierData | null
  /** Veículo (`veicTransp`). */
  vehicle?: VehicleData | null
  /** Reboques (`reboque`). */
  trailers?: VehicleData[] | null
  /** Volumes (`vol`). */
  volumes?: VolumeData[] | null
  /** ICMS retido do transporte (`retTransp`). */
  retainedIcms?: RetainedIcmsTransp | null
  /** Vagão (`vagao`). */
  vagao?: string | null
  /** Balsa (`balsa`). */
  balsa?: string | null
}

/** Observação com nome e texto. */
export interface FieldText {
  /** Nome do campo (`xCampo`), até 20 caracteres. */
  field: string
  /** Texto (`xTexto`), até 60 caracteres. */
  text: string
}

/** Processo referenciado (`procRef`). */
export interface ProcessRef {
  /** Número do processo (`nProc`). */
  number: string
  /** Origem do processo (`indProc`). */
  origin: string
  /** Tipo do ato (`tpAto`). */
  tpAto?: string | null
}

/** Receituário de defensivo agrícola (`defensivo`). */
export interface AgropecuarioDefensivoData {
  /** Número da receita (`nReceituario`). */
  nReceituario: string
  /** CPF do responsável técnico (`CPFRespTec`). */
  cpfRespTec: string
}

/** Guia de trânsito (`guiaTransito`). */
export interface AgropecuarioGuiaData {
  /** Tipo da guia (`tpGuia`). */
  tpGuia: string
  /** UF de emissão (`UFGuia`). */
  ufGuia?: string | null
  /** Série (`serieGuia`). */
  serieGuia?: string | null
  /** Número (`nGuia`). */
  nGuia: string
}

/** Fatura (`fat`). */
export interface BillingInvoice {
  /** Número (`nFat`). */
  number: string
  /** Valor original (`vOrig`). */
  originalValue: Cents
  /** Desconto (`vDesc`). */
  discountValue?: Cents | null
  /** Valor líquido (`vLiq`). */
  netValue: Cents
}

/** Duplicata (`dup`). */
export interface Installment {
  /** Número (`nDup`), por exemplo `'001'`. */
  number: string
  /** Vencimento (`dVenc`), em AAAA-MM-DD. */
  dueDate: string
  /** Valor (`vDup`). */
  value: Cents
}

/** Dedução do fornecimento de cana (`deduc`). */
export interface DeducData {
  /** Descrição (`xDed`). */
  xDed: string
  /** Valor (`vDed`). */
  vDed: Cents
}

/** Fornecimento de cana em um dia (`forDia`). */
export interface ForDiaData {
  /** Dia do mês, de 1 a 31. */
  dia: number
  /** Quantidade (`qtde`). */
  qtde: Cents
}

/** Modalidade de contingência. */
export type ContingencyType = 'svcAn' | 'svcRs' | 'epec' | 'fsDa' | 'fsIa' | 'offline'

/** Arma (`arma`). */
export interface ArmaData {
  /** `'0'` uso permitido, `'1'` uso restrito (`tpArma`). */
  tpArma: string
  /** Número de série da arma (`nSerie`). */
  nSerie: string
  /** Número de série do cano (`nCano`). */
  nCano: string
  /** Descrição (`descr`). */
  descr: string
}

/** Operação com máquina, veículo ou equipamento usado (`indBemMovelUsado` 2 ou 3). */
export type BemCapitalUsado = 'venda' | 'revenda'

/** COFINS-ST (`COFINSST`). */
export interface CofinsStData {
  /** Base de cálculo (`vBC`). */
  vBc?: Cents | null
  /** Alíquota (`pCOFINS`). */
  pCofins?: Rate4 | null
  /** Quantidade tributada (`qBCProd`), em décimos de milésimo. */
  qBcProd?: number | null
  /** Alíquota por unidade (`vAliqProd`), em décimos de milésimo de real. */
  vAliqProd?: number | null
  /** Valor (`vCOFINS`). */
  vCofins: Cents
  /** Se o valor entra no total da nota (`indSomaCOFINSST`). */
  indSomaCofinsSt?: number | null
}

/** Combustível (`comb`). */
export interface CombData {
  /** Código do produto na ANP (`cProdANP`), 9 dígitos. */
  cProdAnp: string
  /** Descrição do produto na ANP (`descANP`). */
  descAnp: string
  /** Percentual de GLP (`pGLP`). */
  pGlp?: string | null
  /** Percentual de gás natural nacional (`pGNn`). */
  pGnN?: string | null
  /** Percentual de gás natural importado (`pGNi`). */
  pGnI?: string | null
  /** Valor de partida (`vPart`). */
  vPart?: string | null
  /** Código CODIF. */
  codif?: string | null
  /** Quantidade à temperatura ambiente (`qTemp`). */
  qTemp?: string | null
  /** UF de consumo (`UFCons`). */
  ufCons: string
  /** CIDE (`CIDE`). */
  cide?: CideData | null
  /** Encerrante (`encerrante`). */
  encerrante?: EncerranteData | null
  /** Percentual de biodiesel na mistura (`pBio`). */
  pBio?: string | null
  /** Origens do combustível (`origComb`). */
  origComb?: OrigCombData[] | null
}

/** Documento referenciado por um item (`DFeReferenciado`). */
export interface DFeReferenciadoData {
  /** Chave de acesso do documento (`chaveAcesso`), 44 dígitos. */
  chaveAcesso: string
  /** Item do documento referenciado (`nItem`). */
  nItem?: string | null
  /**
   * Tributo a estornar do documento referenciado (`indRefPerda`): `'1'` IBS e CBS, `'2'` ICMS,
   * `'3'` os dois.
   */
  indRefPerda?: string | null
}

/** Exportação do item (`detExport`). */
export interface DetExportData {
  /** Ato concessório de drawback (`nDraw`). */
  nDraw?: string | null
  /** Registro de exportação (`nRE`). */
  nRe?: string | null
  /** Chave da NF-e recebida para exportação (`chNFe`). */
  chNfe?: string | null
  /** Quantidade exportada (`qExport`). */
  qExport?: number | null
}

/** Declaração de importação (`DI`). */
export interface DiData {
  /** Número (`nDI`). */
  nDi: string
  /** Data de registro (`dDI`), em AAAA-MM-DD. */
  dDi: string
  /** Local do desembaraço (`xLocDesemb`). */
  xLocDesemb: string
  /** UF do desembaraço (`UFDesemb`). */
  ufDesemb: string
  /** Data do desembaraço (`dDesemb`), em AAAA-MM-DD. */
  dDesemb: string
  /** Via de transporte internacional (`tpViaTransp`). */
  tpViaTransp: string
  /** Valor do AFRMM (`vAFRMM`). */
  vAfrmm?: Cents | null
  /** Forma de importação (`tpIntermedio`). */
  tpIntermedio: string
  /** CNPJ do adquirente ou encomendante (`CNPJ`). */
  cnpj?: string | null
  /** CPF do adquirente ou encomendante (`CPF`). */
  cpf?: string | null
  /** UF do adquirente ou encomendante (`UFTerceiro`). */
  ufTerceiro?: string | null
  /** Código do exportador (`cExportador`). */
  cExportador: string
  /** Adições (`adi`). */
  adi: AdiData[]
}

/** Crédito presumido de ICMS (`gCred`). */
export interface GCredData {
  /** Código do benefício (`cCredPresumido`). */
  cCredPresumido: string
  /** Percentual (`pCredPresumido`). */
  pCredPresumido: Rate4
  /** Valor (`vCredPresumido`). */
  vCredPresumido?: Cents | null
}

/**
 * IBS e CBS do item (`IBSCBS`). Valores e alíquotas são texto já formatado: `'100.00'`,
 * `'0.9000'`.
 */
export interface IbsCbsData {
  /** CST do IBS e da CBS (`CST`). */
  cst: string
  /** Classificação tributária (`cClassTrib`). */
  cClassTrib: string
  /** Se `true`, sai `indDoacao` 1. Padrão: `false`. */
  indDoacao?: boolean
  /** Tributação por alíquota (`gIBSCBS`). Não vai junto com `gIbsCbsMono`. */
  gIbsCbs?: GIbsCbsData | null
  /** Tributação regular (`gTribRegular`). */
  gTribRegular?: GTribRegularData | null
  /** Tributação sem a compra governamental (`gTribCompraGov`). */
  gTribCompraGov?: GTribCompraGovData | null
  /** Tributação monofásica (`gIBSCBSMono`). Não vai junto com `gIbsCbs`. */
  gIbsCbsMono?: GIbsCbsMonoData | null
  /** Transferência de crédito (`gTransfCred`). */
  gTransfCred?: GTransfCredData | null
  /** Crédito presumido do IBS na Zona Franca (`gCredPresIBSZFM`). */
  gCredPresIbsZfm?: GCredPresIbsZfmData | null
  /** Ajuste de competência (`gAjusteCompet`). */
  gAjusteCompet?: GAjusteCompetData | null
  /** Estorno de crédito (`gEstornoCred`). */
  gEstornoCred?: GEstornoCredData | null
  /** Crédito presumido da operação (`gCredPresOper`). */
  gCredPresOper?: GCredPresOperData | null
  /** IBS e CBS que compõem o valor pago pelo optante do Simples Nacional (`gTribSN`, NT 2026.005). */
  gTribSn?: GTribSnData | null
}

/**
 * Identificação do produto (`identProd`, Grupo LC01 da NT 2025.002).  No leiaute ela ocupa o lugar
 * de `veicProd`, `med`, `arma`, `comb` e `nRECOPI`, por isso não pode ir no mesmo item que um
 * deles.
 */
export interface IdentProdData {
  /**
   * Tipo da identificação (`tpIdentProd`): `'01'` RENAVAM, `'02'` TIE ou PRPM, `'03'` RAB, `'04'`
   * IMEI, `'05'` número de série, `'90'` rastreamento de terceiro, `'91'` outra comprovação,
   * `'99'` sem controle.
   */
  tpIdentProd?: string | null
  /** Códigos de identificação (`cIdentProd`), até 500, de 2 a 50 caracteres. */
  cIdentProd?: string[]
  /** Se é veículo automotor (`indAutomotor`). */
  indAutomotor?: boolean | null
}

/** Imposto devolvido (`impostoDevol`). */
export interface ImpostoDevolData {
  /** Percentual da mercadoria devolvida (`pDevol`). */
  pDevol: Rate
  /** IPI devolvido (`vIPIDevol`). */
  vIpiDevol: Cents
}

/** Imposto Seletivo do item (`IS`). Valores e alíquotas são texto já formatado. */
export interface IsData {
  /** CST do IS (`CSTIS`). */
  cstIs: string
  /** Classificação tributária do IS (`cClassTribIS`). */
  cClassTribIs: string
  /** Base de cálculo (`vBCIS`), por exemplo `'100.00'`. */
  vBcIs?: string | null
  /** Alíquota (`pIS`), por exemplo `'5.0000'`. */
  pIs?: string | null
  /** Alíquota por unidade do leiaute antigo (`pISEspec`), que o XSD atual recusa. */
  pIsEspec?: string | null
  /** Unidade tributável (`uTrib`), por exemplo `'LT'`. */
  uTrib?: string | null
  /** Quantidade tributável (`qTrib`), por exemplo `'10.0000'`. */
  qTrib?: string | null
  /** Valor do IS (`vIS`), por exemplo `'5.00'`. */
  vIs: string
}

/** ISSQN do item (`ISSQN`). */
export interface IssqnData {
  /** Base de cálculo (`vBC`). */
  vBc: number
  /** Alíquota (`vAliq`). */
  vAliq: number
  /** Valor do ISSQN (`vISSQN`). */
  vIssqn: number
  /** Município do fato gerador (`cMunFG`), código IBGE. */
  cMunFg: string
  /** Item da lista de serviços da LC 116/2003 (`cListServ`). */
  cListServ: string
  /** Dedução da base (`vDeducao`). */
  vDeducao?: number | null
  /** Outras retenções (`vOutro`). */
  vOutro?: number | null
  /** Desconto incondicionado (`vDescIncond`). */
  vDescIncond?: number | null
  /** Desconto condicionado (`vDescCond`). */
  vDescCond?: number | null
  /** ISS retido (`vISSRet`). */
  vIssRet?: number | null
  /** Exigibilidade do ISS (`indISS`), de `'1'` a `'7'`. */
  indIss?: string | null
  /** Código do serviço no município (`cServico`). */
  cServico?: string | null
  /** Município de incidência (`cMun`), código IBGE. */
  cMun?: string | null
  /** Código do país (`cPais`). */
  cPais?: string | null
  /** Processo que suspende a exigibilidade (`nProcesso`). */
  nProcesso?: string | null
  /** Incentivo fiscal (`indIncentivo`): `'1'` sim, `'2'` não. */
  indIncentivo?: string | null
}

/** Medicamento (`med`). */
export interface MedData {
  /** Registro na Anvisa (`cProdANVISA`) ou `'ISENTO'`. */
  cProdAnvisa?: string | null
  /** Motivo da isenção de registro (`xMotivoIsencao`). */
  xMotivoIsencao?: string | null
  /** Preço máximo ao consumidor (`vPMC`). */
  vPmc: Cents
}

/** Observações do item (`obsItem`). */
export interface ObsItemData {
  /** Observação do contribuinte (`obsCont`). */
  obsCont?: ObsField | null
  /** Observação do Fisco (`obsFisco`). */
  obsFisco?: ObsField | null
}

/** PIS-ST (`PISST`). */
export interface PisStData {
  /** Base de cálculo (`vBC`). */
  vBc?: Cents | null
  /** Alíquota (`pPIS`). */
  pPis?: Rate4 | null
  /** Quantidade tributada (`qBCProd`), em décimos de milésimo. */
  qBcProd?: number | null
  /** Alíquota por unidade (`vAliqProd`), em décimos de milésimo de real. */
  vAliqProd?: number | null
  /** Valor (`vPIS`). */
  vPis: Cents
  /** Se o valor entra no total da nota (`indSomaPISST`). */
  indSomaPisSt?: number | null
}

/** Lote (`rastro`). */
export interface RastroData {
  /** Número do lote (`nLote`). */
  nLote: string
  /** Quantidade no lote (`qLote`). */
  qLote: number
  /** Data de fabricação (`dFab`), em AAAA-MM-DD. */
  dFab: string
  /** Data de validade (`dVal`), em AAAA-MM-DD. */
  dVal: string
  /** Código de agregação (`cAgreg`). */
  cAgreg?: string | null
}

/** Alíquota em centésimos de ponto percentual, inteiro: `1800` é 18%. */
export type Rate = number

/** Alíquota em décimos de milésimo de ponto percentual, inteiro: `16500` é 1,65%. */
export type Rate4 = number

/**
 * Valor do item sem nenhum tributo: `vUnComLiq` e `vProdLiq` (NT 2026.008).  O leiaute exige os
 * dois campos juntos.
 */
export interface ValorLiquidoData {
  /** Valor unitário (`vUnComLiq`), com até 10 casas, por exemplo `'9.1234567891'`. */
  vUnComLiq: string
  /** Valor do item (`vProdLiq`). */
  vProdLiq: Cents
}

/** Veículo novo (`veicProd`). */
export interface VeicProdData {
  /** Tipo da operação (`tpOp`). `'2'` é o faturamento direto para o consumidor final. */
  tpOp: string
  /** Chassi, 17 caracteres. */
  chassi: string
  /** Código da cor na montadora (`cCor`). */
  cCor: string
  /** Descrição da cor (`xCor`). */
  xCor: string
  /** Potência do motor em CV (`pot`). */
  pot: string
  /** Cilindradas (`cilin`). */
  cilin: string
  /** Peso líquido (`pesoL`). */
  pesoL: string
  /** Peso bruto (`pesoB`). */
  pesoB: string
  /** Número de série (`nSerie`). */
  nSerie: string
  /** Tipo de combustível (`tpComb`). */
  tpComb: string
  /** Número do motor (`nMotor`). */
  nMotor: string
  /** Capacidade máxima de tração (`CMT`). */
  cmt: string
  /** Distância entre eixos (`dist`). */
  dist: string
  /** Ano do modelo (`anoMod`). */
  anoMod: string
  /** Ano de fabricação (`anoFab`). */
  anoFab: string
  /** Tipo de pintura (`tpPint`). */
  tpPint: string
  /** Tipo de veículo (`tpVeic`). */
  tpVeic: string
  /** Espécie de veículo (`espVeic`). */
  espVeic: string
  /** Chassi remarcado (`VIN`): `'R'` sim, `'N'` não. */
  vin: string
  /** Condição do veículo (`condVeic`). */
  condVeic: string
  /** Código da marca e do modelo (`cMod`). */
  cMod: string
  /** Código da cor no Denatran (`cCorDENATRAN`). */
  cCorDenatran: string
  /** Lotação (`lota`). */
  lota: string
  /** Restrição (`tpRest`). */
  tpRest: string
}

/** Código IBGE da UF (`'41'`) ou do município (`'4106902'`). */
export type IbgeCode = string

/**
 * Regime tributário do emitente (`CRT`): `'simplesNacional'` 1, `'simplesExcess'` 2 (Simples com
 * excesso de sublimite), `'normal'` 3, `'mei'` 4 (microempreendedor individual).
 *
 * O MEI usa CSOSN em `icmsCst`: 102, 300, 400 ou 900 na NF-e, e 102 ou 300 na NFC-e. Ele não
 * informa `ibsCbs`, `ibsCbsTot`, `tpRegimeIbsCbs` nem `cAtivSn`. Com `ibsCbs` ou `ibsCbsTot`, a
 * nota é recusada, exceto em devolução e em retorno por recusa.
 */
export type TaxRegime = 'simplesNacional' | 'simplesExcess' | 'normal' | 'mei'

/** Transportadora (`transporta`). */
export interface CarrierData {
  /** CNPJ ou CPF, só dígitos. */
  taxId?: string | null
  /** Nome ou razão social (`xNome`). */
  name?: string | null
  /** Inscrição Estadual (`IE`). */
  stateTaxId?: string | null
  /** Sigla da UF. */
  stateCode?: string | null
  /** Endereço completo (`xEnder`). */
  address?: string | null
  /** Município (`xMun`). */
  municipality?: string | null
}

/** ICMS retido do transporte (`retTransp`). */
export interface RetainedIcmsTransp {
  /** Valor do serviço (`vServ`). */
  vServ: Cents
  /** Base da retenção (`vBCRet`). */
  vBcRet: Cents
  /** Alíquota da retenção (`pICMSRet`). */
  pIcmsRet: Rate
  /** ICMS retido (`vICMSRet`). */
  vIcmsRet: Cents
  /** CFOP do transporte. */
  cfop: string
  /** Município do fato gerador (`cMunFG`), código IBGE. */
  cityCode: IbgeCode
}

/** Veículo ou reboque. */
export interface VehicleData {
  /** Placa (`placa`). */
  plate: string
  /** Sigla da UF. */
  stateCode: string
  /** Registro na ANTT (`RNTC`). */
  rntc?: string | null
}

/** Volume transportado (`vol`). */
export interface VolumeData {
  /** Quantidade (`qVol`). */
  quantity?: number | null
  /** Espécie (`esp`), por exemplo `'CAIXA'`. */
  species?: string | null
  /** Marca (`marca`). */
  brand?: string | null
  /** Numeração (`nVol`). */
  number?: string | null
  /** Peso líquido em kg (`pesoL`). */
  netWeight?: number | null
  /** Peso bruto em kg (`pesoB`). */
  grossWeight?: number | null
  /** Lacres (`lacres`). */
  seals?: string[] | null
}

/** CIDE (`CIDE`). */
export interface CideData {
  /** Quantidade tributada (`qBCProd`). */
  qBcProd: string
  /** Alíquota por unidade (`vAliqProd`). */
  vAliqProd: string
  /** Valor (`vCIDE`). */
  vCide: string
}

/** Encerrante da bomba (`encerrante`). */
export interface EncerranteData {
  /** Número do bico (`nBico`). */
  nBico: string
  /** Número da bomba (`nBomba`). */
  nBomba?: string | null
  /** Número do tanque (`nTanque`). */
  nTanque: string
  /** Leitura no início do abastecimento (`vEncIni`). */
  vEncIni: string
  /** Leitura no fim do abastecimento (`vEncFin`). */
  vEncFin: string
}

/** Origem do combustível (`origComb`). */
export interface OrigCombData {
  /** `'0'` nacional, `'1'` importado (`indImport`). */
  indImport: string
  /** Código IBGE da UF de origem (`cUFOrig`). */
  cUfOrig: string
  /** Percentual originário da UF (`pOrig`). */
  pOrig: string
}

/** Adição da declaração de importação (`adi`). */
export interface AdiData {
  /** Número da adição (`nAdicao`). */
  nAdicao?: string | null
  /** Sequência dentro da adição (`nSeqAdic`). */
  nSeqAdic: string
  /** Código do fabricante estrangeiro (`cFabricante`). */
  cFabricante: string
  /** Desconto (`vDescDI`). */
  vDescDi?: Cents | null
  /** Ato concessório de drawback (`nDraw`). */
  nDraw?: string | null
}

/** Ajuste de competência (`gAjusteCompet`). */
export interface GAjusteCompetData {
  /** Período de apuração (`competApur`), por exemplo `'2027-01'`. */
  competApur: string
  /** Valor do IBS (`vIBS`). */
  vIbs: string
  /** Valor da CBS (`vCBS`). */
  vCbs: string
}

/** Crédito presumido do IBS na Zona Franca (`gCredPresIBSZFM`). */
export interface GCredPresIbsZfmData {
  /** Período de apuração (`competApur`), por exemplo `'2027-01'`. */
  competApur?: string | null
  /** Classificação do crédito (`tpCredPresIBSZFM`). */
  tpCredPresIbsZfm: string
  /** Valor do crédito (`vCredPresIBSZFM`). */
  vCredPresIbsZfm: string
}

/** Crédito presumido da operação (`gCredPresOper`). */
export interface GCredPresOperData {
  /** Base de cálculo (`vBCCredPres`). */
  vBcCredPres: string
  /** Código do crédito presumido (`cCredPres`). */
  cCredPres: string
  /** Declaração de pagamento ao fornecedor (`xDecPag`), com o texto do leiaute. */
  xDecPag?: string | null
  /** Crédito do IBS (`gIBSCredPres`). */
  gIbsCredPres?: GIbsCredPresData | null
  /** Crédito da CBS (`gCBSCredPres`). */
  gCbsCredPres?: GIbsCredPresData | null
}

/** Estorno de crédito (`gEstornoCred`). */
export interface GEstornoCredData {
  /** Valor do IBS estornado (`vIBSEstCred`). */
  vIbsEstCred: string
  /** Valor da CBS estornada (`vCBSEstCred`). */
  vCbsEstCred: string
  /**
   * Data da perda, do roubo ou do furto (`dPerda`), em AAAA-MM-DD. Exigida na nota de débito por
   * perda em estoque.
   */
  dPerda?: string | null
}

/** IBS e CBS por alíquota (`gIBSCBS`). */
export interface GIbsCbsData {
  /** Base de cálculo (`vBC`), por exemplo `'1000.00'`. */
  vBc: string
  /** Redução da base de cálculo (`gRedBC`). */
  gRedBc?: GRedBcData | null
  /** IBS da UF (`gIBSUF`). */
  gIbsUf: GIbsUfData
  /** IBS do município (`gIBSMun`). */
  gIbsMun: GIbsMunData
  /** Valor do IBS (`vIBS`). Sem ele, sai a soma da UF e do município. */
  vIbs?: string | null
  /** CBS (`gCBS`). */
  gCbs: GCbsData
}

/**
 * IBS e CBS monofásicos (`gIBSCBSMono`).
 *
 * **Leiaute antigo.** O XSD atual recusa os quatro subgrupos; só os dois totais continuam valendo.
 */
export interface GIbsCbsMonoData {
  /** Tributação padrão (`gMonoPadrao`). */
  gMonoPadrao?: GMonoPadraoData | null
  /** Sujeito a retenção (`gMonoReten`). */
  gMonoReten?: GMonoRetenData | null
  /** Retido antes (`gMonoRet`). */
  gMonoRet?: GMonoRetData | null
  /** Diferimento (`gMonoDif`). */
  gMonoDif?: GMonoDifData | null
  /** Total do IBS monofásico (`vTotIBSMonoItem`). */
  vTotIbsMonoItem: string
  /** Total da CBS monofásica (`vTotCBSMonoItem`). */
  vTotCbsMonoItem: string
}

/** Transferência de crédito (`gTransfCred`). */
export interface GTransfCredData {
  /** Período de apuração (`competApur`), por exemplo `'2027-01'`. O leiaute atual exige. */
  competApur?: string | null
  /** IBS transferido (`vIBS`). */
  vIbs: string
  /** CBS transferida (`vCBS`). */
  vCbs: string
}

/** Tributação sem a compra governamental (`gTribCompraGov`). */
export interface GTribCompraGovData {
  /** Alíquota do IBS da UF (`pAliqIBSUF`). */
  pAliqIbsUf: string
  /** IBS da UF (`vTribIBSUF`). */
  vTribIbsUf: string
  /** Alíquota do IBS do município (`pAliqIBSMun`). */
  pAliqIbsMun: string
  /** IBS do município (`vTribIBSMun`). */
  vTribIbsMun: string
  /** Alíquota da CBS (`pAliqCBS`). */
  pAliqCbs: string
  /** CBS (`vTribCBS`). */
  vTribCbs: string
}

/** Tributação regular (`gTribRegular`). */
export interface GTribRegularData {
  /** CST da tributação regular (`CSTReg`). */
  cstReg: string
  /** Classificação da tributação regular (`cClassTribReg`). */
  cClassTribReg: string
  /** Alíquota efetiva do IBS da UF (`pAliqEfetRegIBSUF`). */
  pAliqEfetRegIbsUf: string
  /** IBS da UF (`vTribRegIBSUF`). */
  vTribRegIbsUf: string
  /** Alíquota efetiva do IBS do município (`pAliqEfetRegIBSMun`). */
  pAliqEfetRegIbsMun: string
  /** IBS do município (`vTribRegIBSMun`). */
  vTribRegIbsMun: string
  /** Alíquota efetiva da CBS (`pAliqEfetRegCBS`). */
  pAliqEfetRegCbs: string
  /** CBS (`vTribRegCBS`). */
  vTribRegCbs: string
}

/** Composição do IBS e da CBS no Simples Nacional: `<gTribSN>` (NT 2026.005). */
export interface GTribSnData {
  /** IBS (`gIBSSN`). */
  gIbsSn?: GTributoSnData | null
  /** CBS (`gCBSSN`). */
  gCbsSn: GTributoSnData
}

/** Observação de um item. */
export interface ObsField {
  /** Nome do campo (`xCampo`), até 20 caracteres. */
  xCampo: string
  /** Texto (`xTexto`), até 60 caracteres. */
  xTexto: string
}

/** Percentual e valor de um crédito presumido. */
export interface GIbsCredPresData {
  /** Percentual (`pCredPres`). */
  pCredPres: string
  /** Valor (`vCredPres`). Não vai junto com `vCredPresCondSus`. */
  vCredPres?: string | null
  /** Valor em condição suspensiva (`vCredPresCondSus`). */
  vCredPresCondSus?: string | null
}

/** CBS (`gCBS`). */
export interface GCbsData {
  /** Alíquota (`pCBS`), por exemplo `'0.9000'`. */
  pCbs: string
  /**
   * Fornecimento ainda tributado por PIS e COFINS, art. 408 da LC 214/2025 (`indTransicao408`).
   * Padrão: `false`.
   */
  indTransicao408?: boolean
  /** Diferimento (`gDif`). */
  gDif?: GDifData | null
  /** Devolução de tributos (`gDevTrib`). */
  gDevTrib?: GDevTribData | null
  /** Redução de alíquota (`gRed`). */
  gRed?: GRedData | null
  /** Alíquota zero em área incentivada (`gALCZFMCBS`). */
  gAlcZfmCbs?: GAlcZfmCbsData | null
  /** Valor (`vCBS`), por exemplo `'9.00'`. */
  vCbs: string
}

/** IBS do município (`gIBSMun`). */
export interface GIbsMunData {
  /** Alíquota (`pIBSMun`), por exemplo `'0.0500'`. */
  pIbsMun: string
  /** Diferimento (`gDif`). */
  gDif?: GDifData | null
  /** Devolução de tributos (`gDevTrib`). */
  gDevTrib?: GDevTribData | null
  /** Redução de alíquota (`gRed`). */
  gRed?: GRedData | null
  /** Valor (`vIBSMun`), por exemplo `'0.50'`. */
  vIbsMun: string
}

/** IBS da UF (`gIBSUF`). */
export interface GIbsUfData {
  /** Alíquota (`pIBSUF`), por exemplo `'0.1000'`. */
  pIbsUf: string
  /** Diferimento (`gDif`). */
  gDif?: GDifData | null
  /** Devolução de tributos (`gDevTrib`). */
  gDevTrib?: GDevTribData | null
  /** Redução de alíquota (`gRed`). */
  gRed?: GRedData | null
  /** Valor (`vIBSUF`), por exemplo `'1.00'`. */
  vIbsUf: string
}

/**
 * Redução da base na venda de bens de capital usados, arts. 406 e 407 da LC 214/2025 (`gRedBC`). O
 * item também precisa de `bemCapitalUsado`.
 */
export interface GRedBcData {
  /** Redução da base do IBS (`vRedBCIBS`). */
  vRedBcIbs?: string | null
  /** Redução da base da CBS (`vRedBCCBS`). */
  vRedBcCbs?: string | null
}

/** Diferimento da tributação monofásica (`gMonoDif`). */
export interface GMonoDifData {
  /** Percentual do IBS (`pDifIBS`). */
  pDifIbs: string
  /** IBS diferido (`vIBSMonoDif`). */
  vIbsMonoDif: string
  /** Percentual da CBS (`pDifCBS`). */
  pDifCbs: string
  /** CBS diferida (`vCBSMonoDif`). */
  vCbsMonoDif: string
}

/** Tributação monofásica padrão (`gMonoPadrao`). */
export interface GMonoPadraoData {
  /** Quantidade tributada (`qBCMono`). */
  qBcMono: string
  /** Alíquota do IBS por unidade (`adRemIBS`). */
  adRemIbs: string
  /** Alíquota da CBS por unidade (`adRemCBS`). */
  adRemCbs: string
  /** Valor do IBS (`vIBSMono`). */
  vIbsMono: string
  /** Valor da CBS (`vCBSMono`). */
  vCbsMono: string
}

/** Tributação monofásica retida antes (`gMonoRet`). */
export interface GMonoRetData {
  /** Quantidade tributada (`qBCMonoRet`). */
  qBcMonoRet: string
  /** Alíquota do IBS por unidade (`adRemIBSRet`). */
  adRemIbsRet: string
  /** Valor do IBS (`vIBSMonoRet`). */
  vIbsMonoRet: string
  /** Alíquota da CBS por unidade (`adRemCBSRet`). */
  adRemCbsRet: string
  /** Valor da CBS (`vCBSMonoRet`). */
  vCbsMonoRet: string
}

/** Tributação monofásica sujeita a retenção (`gMonoReten`). */
export interface GMonoRetenData {
  /** Quantidade tributada (`qBCMonoReten`). */
  qBcMonoReten: string
  /** Alíquota do IBS por unidade (`adRemIBSReten`). */
  adRemIbsReten: string
  /** Valor do IBS (`vIBSMonoReten`). */
  vIbsMonoReten: string
  /** Alíquota da CBS por unidade (`adRemCBSReten`). */
  adRemCbsReten: string
  /** Valor da CBS (`vCBSMonoReten`). */
  vCbsMonoReten: string
}

/** Alíquota e valor de um tributo dentro do Simples Nacional. */
export interface GTributoSnData {
  /** Alíquota (`pIBSSN` ou `pCBSSN`), por exemplo `'0.60'`. */
  aliquota: string
  /** Valor (`vIBSSN` ou `vCBSSN`), por exemplo `'6.00'`. */
  valor: string
}

/**
 * CBS com alíquota zero em área de livre comércio ou na Zona Franca de Manaus: `<gALCZFMCBS>`
 * dentro de `<gCBS>`.
 */
export interface GAlcZfmCbsData {
  /** `'1'`, ou `'2'` se o item tem processo industrial aprovado na Suframa (`tpALCZFMCBS`). */
  tpAlcZfmCbs: string
  /** Número do processo na Suframa (`nProcSuframa`), de 8 a 12 caracteres. */
  nProcSuframa?: string | null
  /** Alíquota efetiva fora da área incentivada (`pAliqEfetRegCBS`). */
  pAliqEfetRegCbs: string
  /** Valor da CBS fora da área incentivada (`vTribRegCBS`). */
  vTribRegCbs: string
}

/** Devolução de tributos (`gDevTrib`). */
export interface GDevTribData {
  /** Percentual de devolução (`pDevTrib`), por exemplo `'20.0000'`. */
  pDevTrib?: string | null
  /** Valor devolvido (`vDevTrib`), por exemplo `'3.00'`. */
  vDevTrib: string
}

/** Diferimento (`gDif`). */
export interface GDifData {
  /** Percentual (`pDif`), por exemplo `'10.0000'`. */
  pDif: string
  /** Valor (`vDif`), por exemplo `'5.00'`. */
  vDif: string
}

/** Redução de alíquota (`gRed`). */
export interface GRedData {
  /** Percentual da redução (`pRedAliq`), por exemplo `'60.0000'`. */
  pRedAliq: string
  /** Alíquota efetiva (`pAliqEfet`), por exemplo `'0.3600'`. */
  pAliqEfet: string
}

/** NF-e ou NFC-e lida de um XML. */
export interface ParsedNFe {
  /** Nota nos tipos usados na emissão. */
  invoice: InvoiceBuildData
  /** Chave de acesso de 44 posições, sem o prefixo `NFe`. */
  accessKey: string
  /** `DigestValue` da assinatura, em base64. A leitura não o confere. */
  signatureDigest?: string | null
  /** Conteúdo do QR Code (`qrCode`). */
  qrCode?: string | null
  /** Endereço de consulta pela chave (`urlChave`). */
  urlChave?: string | null
  /** Protocolo de autorização ou denegação, no `<nfeProc>`. */
  protocol?: ParsedProtocol | null
  /** Cancelamento homologado que acompanha o `<nfeProc>`. */
  cancelEvent?: ParsedEvent | null
  /** Versão do leiaute (`infNFe/@versao`). */
  version: string
  /** Município do fato gerador (`cMunFG`), que pode não ser o do emitente. */
  cMunFg: string
  /** `hashCSRT` do responsável técnico. O CSRT não pode ser obtido a partir dele. */
  hashCsrt?: string | null
  /** Totais do grupo `ICMSTot`, como vieram no XML. */
  totals: ParsedTotals
  /** Detalhes de cada item que não cabem em `InvoiceItemData`, na ordem de `invoice.items`. */
  itemDetails: Array<ParsedItemDetail>
}

/** Protocolo (`infProt`), com o mesmo leiaute na NF-e e no MDF-e. */
export interface ParsedProtocol {
  /** Número do protocolo. Ausente em nota rejeitada. */
  nProt?: string | null
  /** Data e hora do recebimento. */
  dhRecbto: string
  /** Código da situação. */
  cStat: string
  /** Descrição da situação. */
  xMotivo: string
  /** `DigestValue` registrado pela SEFAZ, em base64. */
  digVal?: string | null
  /** Versão do aplicativo da SEFAZ. */
  verAplic?: string | null
}

/** Evento registrado pela SEFAZ (`retEvento/infEvento`). */
export interface ParsedEvent {
  /** Tipo do evento, como `110111`. */
  tpEvento: string
  /** Descrição do evento. */
  xEvento?: string | null
  /** Número sequencial do evento. */
  nSeqEvento?: string | null
  /** Código da situação. */
  cStat: string
  /** Descrição da situação. */
  xMotivo: string
  /** Número do protocolo do evento. */
  nProt?: string | null
  /** Data e hora do registro. */
  dhRegEvento?: string | null
  /** Justificativa, quando o pedido do evento também está no XML. */
  xJust?: string | null
}

/** Valores do grupo `total/ICMSTot`, em centavos. `null` é campo ausente no XML. */
export interface ParsedTotals {
  /** Base do ICMS. */
  vBc?: Cents | null
  /** ICMS. */
  vIcms?: Cents | null
  /** ICMS desonerado. */
  vIcmsDeson?: Cents | null
  /** Fundo de combate à pobreza da UF de destino. */
  vFcpUfDest?: Cents | null
  /** ICMS interestadual da UF de destino. */
  vIcmsUfDest?: Cents | null
  /** ICMS interestadual da UF do remetente. */
  vIcmsUfRemet?: Cents | null
  /** Fundo de combate à pobreza. */
  vFcp?: Cents | null
  /** Base do ICMS por substituição tributária. */
  vBcSt?: Cents | null
  /** ICMS por substituição tributária. */
  vSt?: Cents | null
  /** Fundo de combate à pobreza retido por substituição tributária. */
  vFcpSt?: Cents | null
  /** Fundo de combate à pobreza retido antes por substituição tributária. */
  vFcpStRet?: Cents | null
  /** Quantidade tributada do ICMS monofásico próprio, em centésimos. */
  qBcMono?: Cents | null
  /** ICMS monofásico próprio. */
  vIcmsMono?: Cents | null
  /** Quantidade tributada do ICMS monofásico sujeito a retenção, em centésimos. */
  qBcMonoReten?: Cents | null
  /** ICMS monofásico sujeito a retenção. */
  vIcmsMonoReten?: Cents | null
  /** Quantidade tributada do ICMS monofásico já retido, em centésimos. */
  qBcMonoRet?: Cents | null
  /** ICMS monofásico já retido. */
  vIcmsMonoRet?: Cents | null
  /** Produtos e serviços. */
  vProd?: Cents | null
  /** Frete. */
  vFrete?: Cents | null
  /** Seguro. */
  vSeg?: Cents | null
  /** Desconto. */
  vDesc?: Cents | null
  /** Imposto de importação. */
  vIi?: Cents | null
  /** IPI. */
  vIpi?: Cents | null
  /** IPI devolvido. */
  vIpiDevol?: Cents | null
  /** PIS. */
  vPis?: Cents | null
  /** COFINS. */
  vCofins?: Cents | null
  /** Outras despesas acessórias. */
  vOutro?: Cents | null
  /** Total da nota. */
  vNf?: Cents | null
  /** Total aproximado dos tributos. */
  vTotTrib?: Cents | null
}

/** Item com os textos exatos do XML. */
export interface ParsedItemDetail {
  /** Número do item (`det/@nItem`). */
  itemNumber: number
  /** Quantidade comercial. */
  qCom: string
  /** Valor unitário comercial, com até 10 casas. */
  vUnCom: string
  /** Quantidade tributável. */
  qTrib: string
  /** Valor unitário tributável, com até 10 casas. */
  vUnTrib: string
  /** Grupo do ICMS usado, como `ICMS00` ou `ICMSSN102`. */
  icmsGroup?: string | null
  /** Todos os campos do grupo do ICMS. */
  icms: Array<XmlField>
  /** Campos da partilha do ICMS com a UF de destino (`ICMSUFDest`). */
  icmsUfDest: Array<XmlField>
  /** Campos do IPI fora da tributação: `CNPJProd`, `cSelo`, `qSelo` e `cEnq`. */
  ipi: Array<XmlField>
  /** Alíquota específica do Imposto Seletivo (`adRemIS`). */
  adRemIs?: string | null
}

/** Campo do XML com o nome da tag e o texto original. */
export interface XmlField {
  /** Nome da tag. */
  name: string
  /** Texto da tag. */
  value: string
}
