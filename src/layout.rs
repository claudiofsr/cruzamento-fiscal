//! Fonte única dos leiautes de entrada: structs explícitas com `serde(rename)`.
//!
//! Os cabeçalhos são **derivados das próprias structs** (`CABECALHO_DOC` e
//! `CABECALHO_EFD`), de modo que não existe segunda lista de literais a divergir.
//! A ordem de declaração dos campos é a ordem oficial das colunas.

use serde::{Deserialize, Serialize};
use std::{borrow::Cow, sync::LazyLock};

/// Linha do CSV de Documentos Fiscais (56 colunas, delimitador `;`).
///
/// Todos os campos são texto para preservar o conteúdo original do arquivo
/// (zeros à esquerda, campos vazios). A tipagem ocorre nos pontos de uso.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct DocsFiscais<'a> {
    #[serde(rename = "CNPJ do Contribuinte : NF Item (Todos)")]
    pub contribuinte_cnpj: Cow<'a, str>,
    #[serde(rename = "Nome do Contribuinte : NF Item (Todos)")]
    pub contribuinte_nome: Cow<'a, str>,
    #[serde(rename = "Entrada/Saída : NF (Todos)")]
    pub entrada_ou_saida: Cow<'a, str>,
    #[serde(rename = "CPF/CNPJ do Participante : NF (Todos)")]
    pub participante_cnpj: Cow<'a, str>,
    #[serde(rename = "Nome do Participante : NF (Todos)")]
    pub participante_nome: Cow<'a, str>,
    #[serde(rename = "CRT : NF (Todos)")]
    pub regime_tributario: Cow<'a, str>,
    #[serde(rename = "Observações : NF (Todos)")]
    pub observacoes: Cow<'a, str>,
    #[serde(
        rename = "CTe - Remetente das mercadorias transportadas: CNPJ/CPF de Conhecimento : ConhecimentoValoresPrestacaoServico-Componentes"
    )]
    pub remetente_cnpj1: Cow<'a, str>,
    #[serde(
        rename = "CTe - Remetente das mercadorias transportadas: CNPJ/CPF de Conhecimento : ConhecimentoInformacaoNFe"
    )]
    pub remetente_cnpj2: Cow<'a, str>,
    #[serde(
        rename = "CTe - Remetente das mercadorias transportadas: Nome de Conhecimento : ConhecimentoInformacaoNFe"
    )]
    pub remetente_nome: Cow<'a, str>,
    #[serde(
        rename = "CTe - Remetente das mercadorias transportadas: Município de Conhecimento : ConhecimentoInformacaoNFe"
    )]
    pub remetente_municipio: Cow<'a, str>,
    #[serde(
        rename = "Descrição CTe - Indicador do 'papel' do tomador do serviço de Conhecimento : ConhecimentoValoresPrestacaoServico-Componentes"
    )]
    pub tomador_papel1: Cow<'a, str>,
    #[serde(
        rename = "Descrição CTe - Indicador do 'papel' do tomador do serviço de Conhecimento : ConhecimentoInformacaoNFe"
    )]
    pub tomador_papel2: Cow<'a, str>,
    #[serde(
        rename = "CTe - Outro tipo de Tomador: CNPJ/CPF de Conhecimento : ConhecimentoValoresPrestacaoServico-Componentes"
    )]
    pub tomador_cnpj1: Cow<'a, str>,
    #[serde(
        rename = "CTe - Outro tipo de Tomador: CNPJ/CPF de Conhecimento : ConhecimentoInformacaoNFe"
    )]
    pub tomador_cnpj2: Cow<'a, str>,
    #[serde(
        rename = "CTe - UF do início da prestação de Conhecimento : ConhecimentoValoresPrestacaoServico-Componentes"
    )]
    pub inicio_estado: Cow<'a, str>,
    #[serde(
        rename = "CTe - Nome do Município do início da prestação de Conhecimento : ConhecimentoValoresPrestacaoServico-Componentes"
    )]
    pub inicio_municipio: Cow<'a, str>,
    #[serde(
        rename = "CTe - UF do término da prestação de Conhecimento : ConhecimentoValoresPrestacaoServico-Componentes"
    )]
    pub termino_estado: Cow<'a, str>,
    #[serde(
        rename = "CTe - Nome do Município do término da prestação de Conhecimento : ConhecimentoValoresPrestacaoServico-Componentes"
    )]
    pub termino_municipio: Cow<'a, str>,
    #[serde(
        rename = "CTe - Informações do Destinatário do CT-e: CNPJ/CPF de Conhecimento : ConhecimentoValoresPrestacaoServico-Componentes"
    )]
    pub destinatario_cnpj: Cow<'a, str>,
    #[serde(
        rename = "CTe - Informações do Destinatário do CT-e: Nome de Conhecimento : ConhecimentoValoresPrestacaoServico-Componentes"
    )]
    pub destinatario_nome: Cow<'a, str>,
    #[serde(
        rename = "CTe - Local de Entrega constante na Nota Fiscal: Nome de Conhecimento : ConhecimentoValoresPrestacaoServico-Componentes"
    )]
    pub local_entrega: Cow<'a, str>,
    #[serde(rename = "Descrição da Natureza da Operação : NF Item (Todos)")]
    pub descricao_natureza: Cow<'a, str>,
    #[serde(rename = "Cancelada : NF (Todos)")]
    pub cancelada: Cow<'a, str>,
    #[serde(rename = "Registro de Origem do Item : NF Item (Todos)")]
    pub origem: Cow<'a, str>,
    #[serde(rename = "Natureza da Base de Cálculo do Crédito Descrição : NF Item (Todos)")]
    pub natureza_bc: Cow<'a, str>,
    #[serde(rename = "Modelo - Descrição : NF Item (Todos)")]
    pub modelo: Cow<'a, str>,
    #[serde(rename = "Número da Nota : NF Item (Todos)")]
    pub num_doc: Cow<'a, str>,
    #[serde(rename = "Chave da Nota Fiscal Eletrônica : NF Item (Todos)")]
    pub chave: Cow<'a, str>,
    #[serde(rename = "Inf. NFe - Chave de acesso da NF-e : ConhecimentoInformacaoNFe")]
    pub chave_de_acesso: Cow<'a, str>,
    #[serde(rename = "CTe - Observações Gerais de Conhecimento : ConhecimentoInformacaoNFe")]
    pub observacoes_gerais: Cow<'a, str>,
    #[serde(rename = "Dia da Emissão : NF Item (Todos)")]
    pub dia_emissao: Cow<'a, str>,
    #[serde(rename = "Número da DI : NF Item (Todos)")]
    pub numero_di: Cow<'a, str>,
    #[serde(rename = "Número do Item : NF Item (Todos)")]
    pub numero_item: Cow<'a, str>,
    #[serde(rename = "Código CFOP : NF Item (Todos)")]
    pub cfop: Cow<'a, str>,
    #[serde(rename = "Descrição CFOP : NF Item (Todos)")]
    pub descricao_cfop: Cow<'a, str>,
    #[serde(rename = "Descrição da Mercadoria/Serviço : NF Item (Todos)")]
    pub descricao_mercadoria: Cow<'a, str>,
    #[serde(rename = "Código NCM : NF Item (Todos)")]
    pub ncm: Cow<'a, str>,
    #[serde(rename = "Descrição NCM : NF Item (Todos)")]
    pub descricao_ncm: Cow<'a, str>,
    #[serde(rename = "COFINS: Alíquota ad valorem - Atributo : NF Item (Todos)")]
    pub aliq_cofins: Cow<'a, str>,
    #[serde(rename = "PIS: Alíquota ad valorem - Atributo : NF Item (Todos)")]
    pub aliq_pis: Cow<'a, str>,
    #[serde(rename = "CST COFINS Descrição : NF Item (Todos)")]
    pub cst_descricao_cofins: Cow<'a, str>,
    #[serde(rename = "CST PIS Descrição : NF Item (Todos)")]
    pub cst_descricao_pis: Cow<'a, str>,
    #[serde(rename = "Valor Total : NF (Todos) SOMA")]
    pub valor_total: Cow<'a, str>,
    #[serde(rename = "Valor da Nota Proporcional : NF Item (Todos) SOMA")]
    pub valor_item: Cow<'a, str>,
    #[serde(rename = "Valor dos Descontos : NF Item (Todos) SOMA")]
    pub valor_desconto: Cow<'a, str>,
    #[serde(rename = "Valor Seguro : NF (Todos) SOMA")]
    pub valor_seguro: Cow<'a, str>,
    #[serde(rename = "COFINS: Valor do Tributo : NF Item (Todos) SOMA")]
    pub valor_cofins: Cow<'a, str>,
    #[serde(rename = "PIS: Valor do Tributo : NF Item (Todos) SOMA")]
    pub valor_pis: Cow<'a, str>,
    #[serde(rename = "IPI: Valor do Tributo : NF Item (Todos) SOMA")]
    pub valor_ipi: Cow<'a, str>,
    #[serde(rename = "ISS: Base de Cálculo : NF Item (Todos) SOMA")]
    pub valor_bc_iss: Cow<'a, str>,
    #[serde(rename = "ISS: Valor do Tributo : NF Item (Todos) SOMA")]
    pub valor_iss: Cow<'a, str>,
    #[serde(rename = "ICMS: Alíquota : NF Item (Todos) NOISE OR")]
    pub aliq_icms: Cow<'a, str>,
    #[serde(rename = "ICMS: Base de Cálculo : NF Item (Todos) SOMA")]
    pub valor_bc_icms: Cow<'a, str>,
    #[serde(rename = "ICMS: Valor do Tributo : NF Item (Todos) SOMA")]
    pub valor_icms: Cow<'a, str>,
    #[serde(rename = "ICMS por Substituição: Valor do Tributo : NF Item (Todos) SOMA")]
    pub valor_icms_sub: Cow<'a, str>,
}

/// Linha do CSV da EFD Contribuições (42 colunas, delimitador `|`).
///
/// A ordem de declaração é a do leiaute oficial, mas a validação é por nome:
/// a ordem das colunas no arquivo é livre.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct EfdContrib<'a> {
    #[serde(rename = "Linhas")]
    pub num_linha: Cow<'a, str>,
    #[serde(rename = "Arquivo da EFD Contribuições")]
    pub efd_file: Cow<'a, str>,
    #[serde(rename = "Nº da Linha da EFD")]
    pub efd_line: Cow<'a, str>,
    #[serde(rename = "CNPJ dos Estabelecimentos do Contribuinte")]
    pub cnpj_contribuinte: Cow<'a, str>,
    #[serde(rename = "Nome do Contribuinte")]
    pub nome_contribuinte: Cow<'a, str>,
    #[serde(rename = "Período de Apuração")]
    pub periodo_apuracao: Cow<'a, str>,
    #[serde(rename = "Ano do Período de Apuração")]
    pub periodo_apuracao_ano: Cow<'a, str>,
    #[serde(rename = "Trimestre do Período de Apuração")]
    pub periodo_apuracao_tri: Cow<'a, str>,
    #[serde(rename = "Mês do Período de Apuração")]
    pub periodo_apuracao_mes: Cow<'a, str>,
    #[serde(rename = "Tipo de Operação")]
    pub tipo_de_operacao: Cow<'a, str>,
    #[serde(rename = "Indicador de Origem")]
    pub indicador_origem: Cow<'a, str>,
    #[serde(rename = "Código do Tipo de Crédito")]
    pub codigo_tipo_credito: Cow<'a, str>,
    #[serde(rename = "Tipo de Crédito")]
    pub tipo_de_credito: Cow<'a, str>,
    #[serde(rename = "Registro")]
    pub registro_bloco: Cow<'a, str>,
    #[serde(rename = "Código de Situação Tributária (CST)")]
    pub codigo_cst: Cow<'a, str>,
    #[serde(rename = "Código Fiscal de Operações e Prestações (CFOP)")]
    pub codigo_cfop: Cow<'a, str>,
    #[serde(rename = "Natureza da Base de Cálculo dos Créditos")]
    pub natureza_bc: Cow<'a, str>,
    #[serde(rename = "CNPJ do Participante")]
    pub cnpj_participante: Cow<'a, str>,
    #[serde(rename = "CPF do Participante")]
    pub cpf_participante: Cow<'a, str>,
    #[serde(rename = "Nome do Participante")]
    pub nome_participante: Cow<'a, str>,
    #[serde(rename = "Nº do Documento Fiscal")]
    pub num_doc_fiscal: Cow<'a, str>,
    #[serde(rename = "Chave do Documento")]
    pub chave_documento: Cow<'a, str>,
    #[serde(rename = "Modelo do Documento Fiscal")]
    pub modelo_doc_fiscal: Cow<'a, str>,
    #[serde(rename = "Nº do Item do Documento Fiscal")]
    pub num_item: Cow<'a, str>,
    #[serde(rename = "Tipo do Item")]
    pub tipo_do_item: Cow<'a, str>,
    #[serde(rename = "Descrição do Item")]
    pub descricao_do_item: Cow<'a, str>,
    #[serde(rename = "Código NCM")]
    pub codigo_ncm: Cow<'a, str>,
    #[serde(rename = "Natureza da Operação/Prestação")]
    pub natureza_operacao: Cow<'a, str>,
    #[serde(rename = "Informação Complementar do Documento Fiscal")]
    pub info_complem_doc_fiscal: Cow<'a, str>,
    #[serde(rename = "Escrituração Contábil: Nome da Conta")]
    pub escrituracao_contabil: Cow<'a, str>,
    #[serde(rename = "Data da Emissão do Documento Fiscal")]
    pub data_emissao_nota: Cow<'a, str>,
    #[serde(rename = "Data da Entrada / Aquisição / Execução ou da Saída / Prestação / Conclusão")]
    pub data_lancamento: Cow<'a, str>,
    #[serde(rename = "Valor Total do Item")]
    pub valor_do_item: Cow<'a, str>,
    #[serde(rename = "Valor da Base de Cálculo das Contribuições")]
    pub valor_bc_contrib: Cow<'a, str>,
    #[serde(rename = "Alíquota de PIS/PASEP (em percentual)")]
    pub aliq_pis: Cow<'a, str>,
    #[serde(rename = "Alíquota de COFINS (em percentual)")]
    pub aliq_cofins: Cow<'a, str>,
    #[serde(rename = "Valor de PIS/PASEP")]
    pub valor_de_pis: Cow<'a, str>,
    #[serde(rename = "Valor de COFINS")]
    pub valor_de_cofins: Cow<'a, str>,
    #[serde(rename = "Valor de ISS")]
    pub valor_de_iss: Cow<'a, str>,
    #[serde(rename = "Valor da Base de Cálculo de ICMS")]
    pub valor_bc_icms: Cow<'a, str>,
    #[serde(rename = "Alíquota de ICMS (em percentual)")]
    pub aliq_icms: Cow<'a, str>,
    #[serde(rename = "Valor de ICMS")]
    pub valor_de_icms: Cow<'a, str>,
}

/// Cabeçalhos na ordem declarada, extraídos da própria struct (fonte única).
fn cabecalhos_de<T: Serialize + Default>() -> Vec<String> {
    let mut wtr = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_writer(Vec::new());
    wtr.serialize(T::default()).expect("serializar cabeçalho");
    let bytes = wtr.into_inner().expect("extrair buffer do cabeçalho");
    let mut rdr = csv::ReaderBuilder::new()
        .delimiter(b';')
        .from_reader(bytes.as_slice());
    rdr.headers()
        .expect("ler cabeçalho derivado")
        .iter()
        .map(str::to_string)
        .collect()
}

/// Cabeçalho oficial dos Documentos Fiscais, derivado de [`DocsFiscais`].
pub static CABECALHO_DOC: LazyLock<Vec<String>> =
    LazyLock::new(cabecalhos_de::<DocsFiscais<'static>>);

/// Cabeçalho oficial da EFD Contribuições, derivado de [`EfdContrib`].
pub static CABECALHO_EFD: LazyLock<Vec<String>> =
    LazyLock::new(cabecalhos_de::<EfdContrib<'static>>);

/// Coluna 1 dos Documentos Fiscais: chave própria da linha.
pub const COL_CHAVE: &str = "Chave da Nota Fiscal Eletrônica : NF Item (Todos)";

/// Coluna 2 dos Documentos Fiscais: chaves correlacionadas.
pub const COL_CHAVE_ACESSO: &str = "Inf. NFe - Chave de acesso da NF-e : ConhecimentoInformacaoNFe";

/// Coluna da EFD que contém a chave do documento escriturado.
pub const COL_CHAVE_EFD: &str = "Chave do Documento";

impl DocsFiscais<'_> {
    /// Valor do item em formato numérico nativo (`1234.56`), finito.
    ///
    /// Rejeita o formato brasileiro legado (`1.234,56`), vazio e não finitos.
    #[inline]
    pub fn get_valor_do_item(&self) -> Option<f64> {
        self.valor_item
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
    }

    /// Documento cancelado, sem alocação e tolerante às variações de caixa.
    #[inline]
    pub fn chave_cancelada(&self) -> bool {
        matches!(
            self.cancelada.as_ref(),
            "Sim" | "SIM" | "sim" | "S" | "s" | "True" | "true" | "1"
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn validar(cabecalho: &[String], esperado: usize) {
        assert_eq!(cabecalho.len(), esperado);
        let mut vistos = HashSet::new();
        for nome in cabecalho {
            assert!(!nome.trim().is_empty());
            assert!(vistos.insert(nome.as_str()), "cabeçalho duplicado: {nome}");
        }
    }

    #[test]
    fn cabecalho_doc_tem_56_colunas_unicas() {
        validar(&CABECALHO_DOC, 56);
    }

    #[test]
    fn cabecalho_efd_tem_42_colunas_unicas() {
        validar(&CABECALHO_EFD, 42);
    }

    /// Âncoras de ordem: a ordem de declaração dos campos é o leiaute oficial.
    /// Reordenar campos quebraria a validação dos CSVs do read-xml; estas âncoras
    /// detectam antes.
    #[test]
    fn ancoras_de_ordem_do_layout_doc() {
        assert_eq!(CABECALHO_DOC[0], "CNPJ do Contribuinte : NF Item (Todos)");
        assert_eq!(CABECALHO_DOC[28], COL_CHAVE);
        assert_eq!(CABECALHO_DOC[29], COL_CHAVE_ACESSO);
        assert_eq!(
            CABECALHO_DOC[55],
            "ICMS por Substituição: Valor do Tributo : NF Item (Todos) SOMA"
        );
    }

    #[test]
    fn ancoras_de_ordem_do_layout_efd() {
        assert_eq!(CABECALHO_EFD[0], "Linhas");
        assert_eq!(CABECALHO_EFD[21], COL_CHAVE_EFD);
        assert_eq!(CABECALHO_EFD[41], "Valor de ICMS");
    }

    #[test]
    fn constantes_existem_nos_cabecalhos() {
        assert!(CABECALHO_DOC.iter().any(|c| c == COL_CHAVE));
        assert!(CABECALHO_DOC.iter().any(|c| c == COL_CHAVE_ACESSO));
        assert!(CABECALHO_EFD.iter().any(|c| c == COL_CHAVE_EFD));
    }

    /// Round trip: a linha sobrevive à serialização/desserialização sem alteração.
    #[test]
    fn roundtrip_preserva_linha() {
        let linha = DocsFiscais {
            chave: Cow::Borrowed("11111111111111111111550000000000000000000001"),
            valor_item: Cow::Borrowed("1234.56"),
            ..Default::default()
        };
        let mut wtr = csv::WriterBuilder::new()
            .delimiter(b';')
            .from_writer(Vec::new());
        wtr.serialize(&linha).unwrap();
        let bytes = wtr.into_inner().unwrap();
        let mut rdr = csv::ReaderBuilder::new()
            .delimiter(b';')
            .from_reader(bytes.as_slice());
        let lida: DocsFiscais = rdr.deserialize().next().unwrap().unwrap();
        assert_eq!(lida, linha);
    }

    #[test]
    fn valor_do_item_aceita_nativo_e_rejeita_legado() {
        let com = |v: &str| {
            DocsFiscais {
                valor_item: Cow::Borrowed(v),
                ..Default::default()
            }
            .get_valor_do_item()
        };

        assert_eq!(com("1234.56"), Some(1234.56));
        assert_eq!(com(" 1234.56 "), Some(1234.56));
        assert_eq!(com("1000"), Some(1000.0));
        assert_eq!(com("-10.50"), Some(-10.5));
        assert_eq!(com(""), None);
        assert_eq!(com("<N/D>"), None);
        assert_eq!(com("1.234,56"), None);
        assert_eq!(com("NaN"), None);
        assert_eq!(com("1e999"), None);
    }

    #[test]
    fn chave_cancelada_reconhece_variantes() {
        let com = |v: &str| {
            DocsFiscais {
                cancelada: Cow::Borrowed(v),
                ..Default::default()
            }
            .chave_cancelada()
        };

        for v in ["Sim", "SIM", "sim", "S", "s", "True", "true", "1"] {
            assert!(com(v), "deveria considerar cancelada: {v}");
        }
        for v in ["Não", "Nao", "N", "false", "0", ""] {
            assert!(!com(v), "não deveria considerar cancelada: {v}");
        }
    }
}
