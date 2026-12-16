//! Helpers de teste com dados inteiramente fictícios.
//!
//! Os cabeçalhos vêm de `CABECALHO_DOC`/`CABECALHO_EFD` (derivados das structs) e a
//! fixture da EFD é montada por NOME de campo sobre `EfdContrib`: nada de arrays
//! posicionais duplicando o leiaute.

use serde::Serialize;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};

use crate::{
    CABECALHO_DOC, CABECALHO_EFD, COL_CHAVE, COL_CHAVE_ACESSO, COL_CHAVE_EFD, Chave, Config,
    EfdContrib, calcular_dv,
};

static CONTADOR: AtomicUsize = AtomicUsize::new(0);

/// Diretório temporário removido ao sair do escopo.
pub struct TempDirGuard(PathBuf);

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn new_temp_dir(nome: &str) -> (PathBuf, TempDirGuard) {
    let id = CONTADOR.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("cruzamento_{nome}_{}_{id}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    (dir.clone(), TempDirGuard(dir))
}

/// Chave de 44 dígitos com DV correto, inteiramente fictícia.
pub fn chave_ficticia_valida(modelo: &str, serie_num: &str) -> Chave {
    let corpo = format!("35240100000000000100{modelo}{serie_num:0>21}");
    assert_eq!(corpo.len(), 43);
    let dv = calcular_dv(&corpo).unwrap();
    Chave::new(&format!("{corpo}{dv}")).expect("chave fictícia inválida")
}

/// Cabeçalho da EFD na ordem do leiaute.
pub fn cabecalho_efd() -> Vec<&'static str> {
    CABECALHO_EFD.iter().map(String::as_str).collect()
}

/// Cabeçalho de Documentos Fiscais na ordem do leiaute.
pub fn cabecalho_doc() -> Vec<&'static str> {
    CABECALHO_DOC.iter().map(String::as_str).collect()
}

/// Campos de Documentos Fiscais usados nas fixtures: nome Rust -> cabeçalho.
///
/// Os dois campos quentes vêm das constantes de produção (fonte única); os demais
/// são apenas os que os testes sobrescrevem. Um teste garante que todos existem
/// no cabeçalho derivado.
const CAMPOS_DOC: &[(&str, &str)] = &[
    ("chave", COL_CHAVE),
    ("chave_de_acesso", COL_CHAVE_ACESSO),
    ("cancelada", "Cancelada : NF (Todos)"),
    (
        "valor_item",
        "Valor da Nota Proporcional : NF Item (Todos) SOMA",
    ),
    ("ncm", "Código NCM : NF Item (Todos)"),
    (
        "descricao_mercadoria",
        "Descrição da Mercadoria/Serviço : NF Item (Todos)",
    ),
    ("descricao_ncm", "Descrição NCM : NF Item (Todos)"),
    ("observacoes", "Observações : NF (Todos)"),
    (
        "observacoes_gerais",
        "CTe - Observações Gerais de Conhecimento : ConhecimentoInformacaoNFe",
    ),
    ("numero_di", "Número da DI : NF Item (Todos)"),
    (
        "inicio_municipio",
        "CTe - Nome do Município do início da prestação de Conhecimento : ConhecimentoValoresPrestacaoServico-Componentes",
    ),
    (
        "local_entrega",
        "CTe - Local de Entrega constante na Nota Fiscal: Nome de Conhecimento : ConhecimentoValoresPrestacaoServico-Componentes",
    ),
    (
        "remetente_cnpj1",
        "CTe - Remetente das mercadorias transportadas: CNPJ/CPF de Conhecimento : ConhecimentoValoresPrestacaoServico-Componentes",
    ),
];

/// Campos da EFD que as fixtures sobrescrevem.
const CAMPOS_EFD: &[(&str, &str)] = &[
    ("chave_documento", COL_CHAVE_EFD),
    ("num_item", "Nº do Item do Documento Fiscal"),
    ("cnpj_participante", "CNPJ do Participante"),
    ("cpf_participante", "CPF do Participante"),
];

fn posicao(cabecalho: &[&'static str], nome: &str, origem: &str) -> usize {
    cabecalho
        .iter()
        .position(|&c| c == nome)
        .unwrap_or_else(|| panic!("coluna '{nome}' ausente em {origem}"))
}

/// Posição da coluna de Documentos Fiscais pelo nome de campo Rust.
pub fn indice_doc(campo: &str) -> usize {
    let nome = CAMPOS_DOC
        .iter()
        .find(|&&(k, _)| k == campo)
        .map(|&(_, v)| v)
        .unwrap_or_else(|| panic!("campo DOC não mapeado nas fixtures: {campo}"));
    posicao(&cabecalho_doc(), nome, "CABECALHO_DOC")
}

/// Posição da coluna da EFD pelo nome de campo Rust.
pub fn indice_efd(campo: &str) -> usize {
    let nome = CAMPOS_EFD
        .iter()
        .find(|&&(k, _)| k == campo)
        .map(|&(_, v)| v)
        .unwrap_or_else(|| panic!("campo EFD não mapeado nas fixtures: {campo}"));
    posicao(&cabecalho_efd(), nome, "CABECALHO_EFD")
}

/// Campos de uma struct serializada, na ordem do cabeçalho.
fn campos_de<T: Serialize>(valor: &T) -> Vec<String> {
    let mut wtr = csv::WriterBuilder::new()
        .delimiter(b';')
        .has_headers(false)
        .from_writer(Vec::new());
    wtr.serialize(valor).unwrap();
    let bytes = wtr.into_inner().unwrap();
    let mut rdr = csv::ReaderBuilder::new()
        .delimiter(b';')
        .has_headers(false)
        .from_reader(bytes.as_slice());
    rdr.records()
        .next()
        .unwrap()
        .unwrap()
        .iter()
        .map(str::to_string)
        .collect()
}

/// Linha C170 fictícia (devolução de venda), montada por NOME de campo.
///
/// Os campos informados em `campos` sobrescrevem a base fictícia.
pub fn linha_efd(campos: &[(&str, &str)]) -> Vec<String> {
    let base = EfdContrib {
        num_linha: "158662".into(),
        efd_line: "3052572".into(),
        cnpj_contribuinte: "99.999.999/0001-99".into(),
        nome_contribuinte: "EMPRESA VAREJISTA FICTICIA S/A".into(),
        periodo_apuracao: "2024-04-01".into(),
        periodo_apuracao_ano: "2024".into(),
        periodo_apuracao_tri: "2".into(),
        periodo_apuracao_mes: "4".into(),
        tipo_de_operacao: "1".into(),
        tipo_de_credito: "1".into(),
        registro_bloco: "C170".into(),
        codigo_cst: "53".into(),
        codigo_cfop: "1411".into(),
        natureza_bc: "12".into(),
        cpf_participante: "111.111.111-11".into(),
        nome_participante: "CLIENTE FICTICIO UM".into(),
        num_doc_fiscal: "600547".into(),
        modelo_doc_fiscal: "55 - Nota Fiscal Eletrônica: NF-e".into(),
        num_item: "1".into(),
        tipo_do_item: "00 - Mercadoria para Revenda".into(),
        descricao_do_item: "PRODUTO FICTICIO 14KG BRANCO 110V".into(),
        codigo_ncm: "8450.20.90".into(),
        natureza_operacao: "DEV. VENDA MERC. ADQ. TERCEIROS - TROCA".into(),
        escrituracao_contabil: "04 - Contas de Resultado: DEVOLUCOES DE VENDAS".into(),
        data_emissao_nota: "2024-04-01".into(),
        data_lancamento: "2024-04-01".into(),
        valor_do_item: "660.0".into(),
        valor_bc_contrib: "720.0".into(),
        aliq_pis: "1.65".into(),
        aliq_cofins: "7.6".into(),
        valor_de_pis: "11.88".into(),
        valor_de_cofins: "54.72".into(),
        ..Default::default()
    };

    let mut linha = campos_de(&base);
    for &(campo, valor) in campos {
        linha[indice_efd(campo)] = valor.to_string();
    }
    linha
}

/// Linha de Documento Fiscal com células vazias, exceto nos campos informados.
pub fn linha_doc(campos: &[(&str, &str)]) -> Vec<String> {
    let mut linha = vec![String::new(); CABECALHO_DOC.len()];
    for &(campo, valor) in campos {
        linha[indice_doc(campo)] = valor.to_string();
    }
    linha
}

/// Formata os 44 dígitos como a EFD os exibe: UF-AAMM-CNPJ-MOD-SERIE-NUMERO-CODIGO-DV.
pub fn formatar_chave_efd(chave: &str) -> String {
    let c = |ini: usize, fim: usize| &chave[ini..fim];
    let cnpj = format!(
        "{}.{}.{}/{}-{}",
        c(6, 8),
        c(8, 11),
        c(11, 14),
        c(14, 18),
        c(18, 20)
    );
    let milhar = |ini: usize| {
        format!(
            "{}.{}.{}",
            c(ini, ini + 3),
            c(ini + 3, ini + 6),
            c(ini + 6, ini + 9)
        )
    };
    format!(
        "{}-{}-{cnpj}-{}-{}-{}-{}-{}",
        c(0, 2),
        c(2, 6),
        c(20, 22),
        c(22, 25),
        milhar(25),
        milhar(34),
        c(43, 44)
    )
}

pub fn escrever_csv(
    path: &Path,
    delimitador: u8,
    estilo: csv::QuoteStyle,
    cabecalho: &[&str],
    linhas: &[Vec<String>],
) {
    let mut wtr = csv::WriterBuilder::new()
        .delimiter(delimitador)
        .quote_style(estilo)
        .from_path(path)
        .unwrap();
    wtr.write_record(cabecalho).unwrap();
    for linha in linhas {
        wtr.write_record(linha).unwrap();
    }
    wtr.flush().unwrap();
}

/// Configuração de teste, sem CLI e com destino fixo no diretório temporário.
pub fn mock_config(dir: &Path, efd_path: PathBuf, arquivos_csv: Vec<PathBuf>) -> Config {
    Config {
        efd_path,
        arquivos_csv,
        target: dir.join("ZZZ-000000-Resultado.csv"),
        verbose: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Guarda das fixtures: todo cabeçalho declarado aqui existe no leiaute derivado.
    #[test]
    fn campos_das_fixtures_existem_no_leiaute() {
        let doc = cabecalho_doc();
        for &(campo, nome) in CAMPOS_DOC {
            assert!(doc.contains(&nome), "campo {campo} -> '{nome}' ausente");
        }
        let efd = cabecalho_efd();
        for &(campo, nome) in CAMPOS_EFD {
            assert!(efd.contains(&nome), "campo {campo} -> '{nome}' ausente");
        }
    }

    #[test]
    fn linha_efd_tem_a_largura_do_leiaute() {
        assert_eq!(linha_efd(&[]).len(), CABECALHO_EFD.len());
        assert_eq!(linha_doc(&[]).len(), CABECALHO_DOC.len());
    }
}
