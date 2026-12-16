//! Enriquecimento do CSV consolidado: resumos por chave e metadados correlacionados.
//!
//! Duas passagens sobre o mesmo arquivo. A primeira coleta resumos e relações; a
//! segunda grava `<nome>.enriquecido.csv` injetando informações de CT-es em NF-es e
//! vice-versa.
//!
//! Mandamento 02: campo ausente é célula vazia. Nada é inventado — nem `<N/D>`,
//! nem zeros, nem NCM placeholder. Só se anexa informação que existe.

use serde::{Deserialize, Serialize};
use std::{
    borrow::Cow,
    collections::{HashMap, HashSet},
    fs::File,
    io::BufWriter,
    path::{Path, PathBuf},
};

use crate::{
    Chave, Correlacoes, DocsFiscais, Grafo, SpedError, SpedResult, docs::registrar_correlacoes,
    fmt_milhares, utils::build_csv_reader, validar_colunas_csv,
};

/// Metade da quarta casa decimal: valores absolutos menores são desconsiderados nos resumos.
const DELTA: f64 = 0.00005;

/// Limites de anexação de metadados por coluna e por linha.
#[derive(Debug, Clone, Copy)]
pub struct Opcoes {
    pub max_char: usize,
    pub max_info: usize,
    pub max_item: usize,
}

impl Default for Opcoes {
    fn default() -> Self {
        Self {
            max_char: 3000,
            max_info: 10,
            max_item: 10,
        }
    }
}

impl Opcoes {
    /// Anexa ` [Info do CT-e: valor]` (ou `da NF-e`) respeitando `max_char`.
    ///
    /// Valor vazio é ausência: nunca é injetado.
    pub fn append(&self, campo: &mut Cow<'_, str>, valor: &str, rotulo: &str) {
        let valor = valor.trim();
        if valor.is_empty() {
            return;
        }

        let artigo = if rotulo == "NF-e" { 'a' } else { 'o' };
        let sufixo = 13 + rotulo.chars().count() + valor.chars().count();
        if campo.chars().count() + sufixo <= self.max_char {
            use std::fmt::Write;
            let _ = write!(campo.to_mut(), " [Info d{artigo} {rotulo}: {valor}]");
        }
    }
}

/// Metadados de CT-e injetados nas linhas de NF-e (16 campos).
#[derive(Debug, Default, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CteMetadados {
    pub remetente_cnpj1: String,
    pub remetente_cnpj2: String,
    pub tomador_papel1: String,
    pub tomador_papel2: String,
    pub tomador_cnpj1: String,
    pub tomador_cnpj2: String,
    pub inicio_estado: String,
    pub inicio_municipio: String,
    pub termino_estado: String,
    pub termino_municipio: String,
    pub destinatario_cnpj: String,
    pub destinatario_nome: String,
    pub local_entrega: String,
    pub descricao_natureza: String,
    pub observacoes_gerais: String,
    pub descricao_cfop: String,
}

impl CteMetadados {
    pub fn extrair(linha: &DocsFiscais) -> Self {
        Self {
            remetente_cnpj1: linha.remetente_cnpj1.trim().to_string(),
            remetente_cnpj2: linha.remetente_cnpj2.trim().to_string(),
            tomador_papel1: linha.tomador_papel1.trim().to_string(),
            tomador_papel2: linha.tomador_papel2.trim().to_string(),
            tomador_cnpj1: linha.tomador_cnpj1.trim().to_string(),
            tomador_cnpj2: linha.tomador_cnpj2.trim().to_string(),
            inicio_estado: linha.inicio_estado.trim().to_string(),
            inicio_municipio: linha.inicio_municipio.trim().to_string(),
            termino_estado: linha.termino_estado.trim().to_string(),
            termino_municipio: linha.termino_municipio.trim().to_string(),
            destinatario_cnpj: linha.destinatario_cnpj.trim().to_string(),
            destinatario_nome: linha.destinatario_nome.trim().to_string(),
            local_entrega: linha.local_entrega.trim().to_string(),
            descricao_natureza: linha.descricao_natureza.trim().to_string(),
            observacoes_gerais: linha.observacoes_gerais.trim().to_string(),
            descricao_cfop: linha.descricao_cfop.trim().to_string(),
        }
    }

    pub fn injetar(&self, linha: &mut DocsFiscais, opcoes: &Opcoes) {
        let campos = [
            (&mut linha.remetente_cnpj1, self.remetente_cnpj1.as_str()),
            (&mut linha.remetente_cnpj2, self.remetente_cnpj2.as_str()),
            (&mut linha.tomador_papel1, self.tomador_papel1.as_str()),
            (&mut linha.tomador_papel2, self.tomador_papel2.as_str()),
            (&mut linha.tomador_cnpj1, self.tomador_cnpj1.as_str()),
            (&mut linha.tomador_cnpj2, self.tomador_cnpj2.as_str()),
            (&mut linha.inicio_estado, self.inicio_estado.as_str()),
            (&mut linha.inicio_municipio, self.inicio_municipio.as_str()),
            (&mut linha.termino_estado, self.termino_estado.as_str()),
            (
                &mut linha.termino_municipio,
                self.termino_municipio.as_str(),
            ),
            (
                &mut linha.destinatario_cnpj,
                self.destinatario_cnpj.as_str(),
            ),
            (
                &mut linha.destinatario_nome,
                self.destinatario_nome.as_str(),
            ),
            (&mut linha.local_entrega, self.local_entrega.as_str()),
            (
                &mut linha.descricao_natureza,
                self.descricao_natureza.as_str(),
            ),
            (
                &mut linha.observacoes_gerais,
                self.observacoes_gerais.as_str(),
            ),
            (&mut linha.descricao_cfop, self.descricao_cfop.as_str()),
        ];
        for (destino, valor) in campos {
            opcoes.append(destino, valor, "CT-e");
        }
    }
}

/// Metadados de NF-e injetados nas linhas de CT-e (9 campos textuais; NCM vai em `DocSummary`).
#[derive(Debug, Default, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NfeMetadados {
    pub contribuinte_nome: String,
    pub participante_nome: String,
    pub observacoes: String,
    pub numero_di: String,
    pub descricao_cfop: String,
    pub descricao_mercadoria: String,
    pub descricao_ncm: String,
    pub cst_descricao_cofins: String,
    pub cst_descricao_pis: String,
}

impl NfeMetadados {
    pub fn extrair(linha: &DocsFiscais) -> Self {
        Self {
            contribuinte_nome: linha.contribuinte_nome.trim().to_string(),
            participante_nome: linha.participante_nome.trim().to_string(),
            observacoes: linha.observacoes.trim().to_string(),
            numero_di: linha.numero_di.trim().to_string(),
            descricao_cfop: linha.descricao_cfop.trim().to_string(),
            descricao_mercadoria: linha.descricao_mercadoria.trim().to_string(),
            descricao_ncm: linha.descricao_ncm.trim().to_string(),
            cst_descricao_cofins: linha.cst_descricao_cofins.trim().to_string(),
            cst_descricao_pis: linha.cst_descricao_pis.trim().to_string(),
        }
    }

    pub fn injetar(&self, linha: &mut DocsFiscais, opcoes: &Opcoes) {
        let campos = [
            (
                &mut linha.contribuinte_nome,
                self.contribuinte_nome.as_str(),
            ),
            (
                &mut linha.participante_nome,
                self.participante_nome.as_str(),
            ),
            (&mut linha.observacoes, self.observacoes.as_str()),
            (&mut linha.numero_di, self.numero_di.as_str()),
            (&mut linha.descricao_cfop, self.descricao_cfop.as_str()),
            (
                &mut linha.descricao_mercadoria,
                self.descricao_mercadoria.as_str(),
            ),
            (&mut linha.descricao_ncm, self.descricao_ncm.as_str()),
            (
                &mut linha.cst_descricao_cofins,
                self.cst_descricao_cofins.as_str(),
            ),
            (
                &mut linha.cst_descricao_pis,
                self.cst_descricao_pis.as_str(),
            ),
        ];
        for (destino, valor) in campos {
            opcoes.append(destino, valor, "NF-e");
        }
    }
}

/// Metadados do item de maior valor de uma chave.
#[derive(Debug)]
pub enum Metadados {
    Cte(CteMetadados),
    Nfe(NfeMetadados),
}

/// Resumo de uma chave: quantidade de itens, valores e metadados do item de maior valor.
#[derive(Debug, Default)]
pub struct DocSummary {
    pub num_de_itens: usize,
    pub item_valor_total: f64,
    pub item_valor_maximo: f64,
    pub metadados: Option<Metadados>,
    /// NCM válido do item de maior valor da NF-e (vazio se nenhum).
    pub ncm: String,
    /// Valor do item que definiu `ncm`; 0.0 se nenhum item tem NCM válido.
    pub ncm_valor_maximo: f64,
    /// Soma de valor por NCM válido entre todos os itens da NF-e.
    pub ncm_valores: HashMap<String, f64>,
}

/// Resultado da primeira passagem.
#[derive(Debug)]
pub struct Resumos {
    pub ctes: HashMap<Chave, DocSummary>,
    pub nfes: HashMap<Chave, DocSummary>,
    pub grafo: Grafo,
    pub linhas: usize,
}

/// Resultado da segunda passagem.
#[derive(Debug)]
pub struct Enriquecimento {
    pub caminho: PathBuf,
    pub linhas: usize,
    pub alteradas: usize,
}

/// Primeira passagem: resumos por chave e grafo de correlações do próprio CSV.
///
/// Documentos cancelados não geram resumo nem relação. Itens com |valor| < DELTA não
/// entram nos resumos, mas suas relações são coletadas normalmente.
pub fn coletar_resumos(path: &Path) -> SpedResult<Resumos> {
    let mut rdr = build_csv_reader(path, b';')?;
    let headers = rdr.headers()?.clone();
    validar_colunas_csv(&headers, path)?;

    let mut correlacoes = Correlacoes::default();
    let mut ctes: HashMap<Chave, DocSummary> = HashMap::new();
    let mut nfes: HashMap<Chave, DocSummary> = HashMap::new();
    let mut linhas = 0usize;
    let mut record = csv::StringRecord::new();

    while rdr
        .read_record(&mut record)
        .map_err(|e| SpedError::from_csv(e, path.to_path_buf(), linhas + 2))?
    {
        linhas += 1;
        let linha: DocsFiscais = record
            .deserialize(None)
            .map_err(|e| SpedError::from_csv(e, path.to_path_buf(), linhas + 1))?;
        if linha.chave_cancelada() {
            continue;
        }

        registrar_correlacoes(&linha.chave, &linha.chave_de_acesso, &mut correlacoes);

        let Some(chave) = Chave::new(&linha.chave) else {
            continue;
        };
        let Some(valor) = linha
            .get_valor_do_item()
            .map(f64::abs)
            .filter(|v| *v >= DELTA)
        else {
            continue;
        };

        let mapa = if chave.is_cte() {
            &mut ctes
        } else if chave.is_nfe() {
            &mut nfes
        } else {
            continue;
        };

        let resumo: &mut DocSummary = mapa.entry(chave).or_default();
        resumo.item_valor_total += valor;
        resumo.num_de_itens += 1;

        if chave.is_nfe() && ncm_valido(&linha.ncm) {
            let ncm = linha.ncm.trim();
            *resumo.ncm_valores.entry(ncm.to_string()).or_insert(0.0) += valor;
            if valor > resumo.ncm_valor_maximo {
                resumo.ncm_valor_maximo = valor;
                resumo.ncm = ncm.to_string();
            }
        }

        if resumo.metadados.is_none() || valor > resumo.item_valor_maximo {
            resumo.item_valor_maximo = valor;
            resumo.metadados = Some(if chave.is_nfe() {
                Metadados::Nfe(NfeMetadados::extrair(&linha))
            } else {
                Metadados::Cte(CteMetadados::extrair(&linha))
            });
        }
    }

    println!(
        "  Resumos: {} CT-es | {} NF-es | {} linha(s) lida(s)",
        fmt_milhares(ctes.len()),
        fmt_milhares(nfes.len()),
        fmt_milhares(linhas),
    );

    Ok(Resumos {
        ctes,
        nfes,
        grafo: Grafo::new(correlacoes.cte_nfes, &correlacoes.cte_cte),
        linhas,
    })
}

/// Ordena correlacionados por valor máximo desc, valor total desc e chave asc.
fn ordenar<'a>(
    relacionados: &HashSet<Chave>,
    mapa: &'a HashMap<Chave, DocSummary>,
) -> Vec<(&'a Chave, &'a DocSummary)> {
    let mut docs: Vec<(&'a Chave, &'a DocSummary)> = relacionados
        .iter()
        .filter_map(|chave| mapa.get_key_value(chave))
        .collect();

    docs.sort_unstable_by(|a, b| {
        b.1.item_valor_maximo
            .total_cmp(&a.1.item_valor_maximo)
            .then_with(|| b.1.item_valor_total.total_cmp(&a.1.item_valor_total))
            .then_with(|| a.0.cmp(b.0))
    });

    docs
}

fn resumo_texto(
    rotulo_origem: &str,
    chave: Chave,
    rotulo_destino: &str,
    docs: &[(&Chave, &DocSummary)],
) -> String {
    let soma: f64 = docs.iter().map(|(_, s)| s.item_valor_total).sum();
    let lista = docs
        .iter()
        .map(|(c, _)| c.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    let plural = if docs.len() > 1 { "s" } else { "" };

    format!(
        "{rotulo_origem}: {chave}, {} {rotulo_destino}{plural}: [{lista}] de valor total = {:.2}",
        docs.len(),
        soma.abs()
    )
}

/// NCM aproveitável: exatamente 8 dígitos e ao menos um diferente de zero.
///
/// Rejeita ausência, placeholder zerado e código malformado — nada disso pode ser
/// injetado num CT-e como se fosse informação válida.
fn ncm_valido(ncm: &str) -> bool {
    let ncm = ncm.trim();
    ncm.len() == 8 && ncm.bytes().all(|b| b.is_ascii_digit()) && ncm.bytes().any(|b| b != b'0')
}

fn adicionar_ctes_em_nfe(
    linha: &mut DocsFiscais,
    chave: Chave,
    resumos: &Resumos,
    opcoes: &Opcoes,
) -> bool {
    let Some(ctes) = resumos.grafo.nfe_ctes.get(&chave) else {
        return false;
    };
    let docs = ordenar(ctes, &resumos.ctes);
    if docs.is_empty() {
        return false;
    }

    linha.chave_de_acesso = resumo_texto("NFe", chave, "CTe", &docs).into();
    for (_, resumo) in docs.iter().take(opcoes.max_info) {
        if let Some(Metadados::Cte(m)) = &resumo.metadados {
            m.injetar(linha, opcoes);
        }
    }
    true
}

/// Formata os Top `opcoes.max_item` NCMs (decrescente por valor) respeitando `opcoes.max_char`.
fn formatar_top_ncms(
    docs: &[(&Chave, &DocSummary)],
    base_len: usize,
    opcoes: &Opcoes,
) -> Option<String> {
    if opcoes.max_item == 0 {
        return None;
    }

    let mut por_ncm: HashMap<&str, f64> = HashMap::new();
    for (_, resumo) in docs {
        for (ncm, &valor) in &resumo.ncm_valores {
            *por_ncm.entry(ncm.as_str()).or_insert(0.0) += valor;
        }
    }

    let total: f64 = por_ncm.values().sum();
    if total <= 0.0 {
        return None;
    }

    let mut itens: Vec<(&str, f64)> = por_ncm.into_iter().collect();
    itens.sort_unstable_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(b.0)));

    let mut out = if base_len > 0 {
        String::from(" [Top NCMs: ")
    } else {
        String::from("[Top NCMs: ")
    };
    let mut adicionados = 0usize;

    for (ncm, valor) in itens.into_iter().take(opcoes.max_item) {
        let pct = (valor / total) * 100.0;
        let trecho = if adicionados == 0 {
            format!("{ncm} = R$ {valor:.2} ({pct:.2}%)")
        } else {
            format!("; {ncm} = R$ {valor:.2} ({pct:.2}%)")
        };
        if base_len + out.chars().count() + trecho.chars().count() + 1 > opcoes.max_char {
            break;
        }
        out.push_str(&trecho);
        adicionados += 1;
    }

    if adicionados == 0 {
        return None;
    }
    out.push(']');
    Some(out)
}

fn adicionar_nfes_em_cte(
    linha: &mut DocsFiscais,
    chave: Chave,
    resumos: &Resumos,
    opcoes: &Opcoes,
) -> bool {
    let Some(nfes) = resumos.grafo.cte_nfes.get(&chave) else {
        return false;
    };
    let docs = ordenar(nfes, &resumos.nfes);
    if docs.is_empty() {
        return false;
    }

    linha.chave_de_acesso = resumo_texto("CTe", chave, "NFe", &docs).into();
    let base_len = linha.descricao_ncm.chars().count();
    if let Some(top_ncms) = formatar_top_ncms(&docs, base_len, opcoes) {
        linha.descricao_ncm.to_mut().push_str(&top_ncms);
    }

    for (_, resumo) in docs.iter().take(opcoes.max_info) {
        if let Some(Metadados::Nfe(m)) = &resumo.metadados {
            m.injetar(linha, opcoes);
        }
    }
    // NCM válido do item de maior valor entre todas as NF-es; empate mantém a ordem de `docs`.
    let mut lider: Option<&DocSummary> = None;
    for &(_, resumo) in &docs {
        if ncm_valido(&resumo.ncm)
            && lider.is_none_or(|l| resumo.ncm_valor_maximo > l.ncm_valor_maximo)
        {
            lider = Some(resumo);
        }
    }
    if let Some(resumo) = lider {
        linha.ncm = resumo.ncm.trim().to_string().into();
    }
    true
}

/// Segunda passagem: grava `<nome>.enriquecido.csv` com as linhas enriquecidas.
pub fn enriquecer(path: &Path, resumos: &Resumos, opcoes: &Opcoes) -> SpedResult<Enriquecimento> {
    let caminho = path.with_extension("enriquecido.csv");
    let mut rdr = build_csv_reader(path, b';')?;
    let headers = rdr.headers()?.clone();
    validar_colunas_csv(&headers, path)?;

    let mut wtr = csv::WriterBuilder::new()
        .delimiter(b';')
        .has_headers(false)
        .quote_style(csv::QuoteStyle::Necessary)
        .double_quote(true)
        .from_writer(BufWriter::with_capacity(
            1024 * 1024,
            File::create(&caminho)?,
        ));
    wtr.write_record(&headers)?;

    let mut record = csv::StringRecord::new();
    let mut linhas = 0usize;
    let mut alteradas = 0usize;

    while rdr
        .read_record(&mut record)
        .map_err(|e| SpedError::from_csv(e, path.to_path_buf(), linhas + 2))?
    {
        linhas += 1;
        let mut linha: DocsFiscais = record
            .deserialize(None)
            .map_err(|e| SpedError::from_csv(e, path.to_path_buf(), linhas + 1))?;
        let mut mudou = false;

        if let Some(chave) = Chave::new(&linha.chave) {
            if linha.chave.as_ref() != chave.as_str() {
                linha.chave = chave.as_str().to_string().into();
            }
            if !linha.chave_cancelada() {
                if chave.is_nfe() {
                    mudou = adicionar_ctes_em_nfe(&mut linha, chave, resumos, opcoes);
                } else if chave.is_cte() {
                    mudou = adicionar_nfes_em_cte(&mut linha, chave, resumos, opcoes);
                }
            }
        }

        // Chave isolada nesta coluna sai como 44 dígitos limpos; listas ficam intactas.
        if let Some(k) = Chave::new(&linha.chave_de_acesso)
            && linha.chave_de_acesso.as_ref() != k.as_str()
        {
            linha.chave_de_acesso = k.as_str().to_string().into();
        }

        wtr.serialize(&linha)?;
        if mudou {
            alteradas += 1;
        }
    }
    wtr.flush()?;

    println!(
        "  Enriquecidas {} de {} linha(s) -> <{}>",
        fmt_milhares(alteradas),
        fmt_milhares(linhas),
        caminho.display(),
    );

    Ok(Enriquecimento {
        caminho,
        linhas,
        alteradas,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        comum::{
            cabecalho_doc, chave_ficticia_valida, escrever_csv, indice_doc, linha_doc, new_temp_dir,
        },
        validar_colunas_csv,
    };

    fn linha(chave: Chave, valor: &str, extras: &[(&str, &str)]) -> Vec<String> {
        let mut campos = vec![("chave", chave.as_str()), ("valor_item", valor)];
        campos.extend_from_slice(extras);
        linha_doc(&campos)
    }

    fn escrever(path: &Path, linhas: &[Vec<String>]) {
        escrever_csv(
            path,
            b';',
            csv::QuoteStyle::Necessary,
            &cabecalho_doc(),
            linhas,
        );
    }

    fn ler_saida(path: &Path) -> Vec<csv::StringRecord> {
        let mut rdr = csv::ReaderBuilder::new()
            .delimiter(b';')
            .from_path(path)
            .unwrap();
        rdr.records().map(|r| r.unwrap()).collect()
    }

    #[test]
    fn append_ignora_vazio_e_respeita_limite() {
        let opcoes = Opcoes {
            max_char: 40,
            ..Opcoes::default()
        };
        let mut campo = Cow::Borrowed("Base");

        opcoes.append(&mut campo, "   ", "NF-e");
        assert_eq!(campo, "Base");
        opcoes.append(&mut campo, "", "CT-e");
        assert_eq!(campo, "Base");
        opcoes.append(&mut campo, "Valor", "NF-e");
        assert_eq!(campo, "Base [Info da NF-e: Valor]");
        opcoes.append(&mut campo, "MuitoGrandeParaCaber", "CT-e");
        assert_eq!(campo, "Base [Info da NF-e: Valor]");
    }

    #[test]
    fn resumos_ignoram_canceladas_e_valores_abaixo_de_delta() {
        let (dir, _g) = new_temp_dir("resumos_filtro");
        let path = dir.join("consolidado.csv");
        let nfe = chave_ficticia_valida("55", "1");

        escrever(
            &path,
            &[
                linha(
                    nfe,
                    "9999.00",
                    &[("cancelada", "Sim"), ("descricao_mercadoria", "CANCELADA")],
                ),
                linha(nfe, "0.00001", &[("descricao_mercadoria", "IRRELEVANTE")]),
                linha(nfe, "150.00", &[("descricao_mercadoria", "ITEM MENOR")]),
                linha(nfe, "350.50", &[("descricao_mercadoria", "ITEM MAIOR")]),
            ],
        );

        let r = coletar_resumos(&path).unwrap();
        let s = &r.nfes[&nfe];
        assert_eq!(s.num_de_itens, 2);
        assert!((s.item_valor_total - 500.50).abs() < 1e-6);
        assert!((s.item_valor_maximo - 350.50).abs() < 1e-6);
        match s.metadados.as_ref().unwrap() {
            Metadados::Nfe(m) => assert_eq!(m.descricao_mercadoria, "ITEM MAIOR"),
            _ => panic!("esperado Metadados::Nfe"),
        }
    }

    /// Regressão: relações não dependem do valor do item (filtro DELTA).
    #[test]
    fn relacoes_independem_do_valor_do_item() {
        let (dir, _g) = new_temp_dir("resumos_valor_zero");
        let path = dir.join("consolidado.csv");
        let nfe = chave_ficticia_valida("55", "10");
        let cte = chave_ficticia_valida("57", "20");

        escrever(
            &path,
            &[linha(cte, "0.00", &[("chave_de_acesso", nfe.as_str())])],
        );

        let r = coletar_resumos(&path).unwrap();
        assert!(r.ctes.is_empty());
        assert_eq!(r.grafo.cte_nfes[&cte], HashSet::from([nfe]));
    }

    #[test]
    fn ordenacao_por_valor_e_limite_de_max_info() {
        let (dir, _g) = new_temp_dir("ordenacao");
        let path = dir.join("consolidado.csv");
        let nfe = chave_ficticia_valida("55", "1");
        let menor = chave_ficticia_valida("57", "1");
        let maior = chave_ficticia_valida("57", "2");
        let medio = chave_ficticia_valida("57", "3");

        escrever(
            &path,
            &[
                linha(nfe, "1000.00", &[]),
                linha(
                    menor,
                    "100.00",
                    &[
                        ("chave_de_acesso", nfe.as_str()),
                        ("inicio_municipio", "CURITIBA"),
                    ],
                ),
                linha(
                    maior,
                    "500.00",
                    &[
                        ("chave_de_acesso", nfe.as_str()),
                        ("inicio_municipio", "CAMPINAS"),
                    ],
                ),
                linha(
                    medio,
                    "300.00",
                    &[
                        ("chave_de_acesso", nfe.as_str()),
                        ("inicio_municipio", "SOROCABA"),
                    ],
                ),
            ],
        );

        let r = coletar_resumos(&path).unwrap();
        let opcoes = Opcoes {
            max_info: 2,
            ..Opcoes::default()
        };
        let out = enriquecer(&path, &r, &opcoes).unwrap();
        // As 4 linhas tem correlacao: a NF-e e citada pelos 3 CT-es e cada CT-e cita a NF-e.
        assert_eq!(out.alteradas, 4);

        let registros = ler_saida(&out.caminho);
        let texto = registros[0].get(indice_doc("chave_de_acesso")).unwrap();
        assert!(texto.contains(&format!("[{}, {}, {}]", maior, medio, menor)));
        assert!(texto.contains("900.00"));

        let municipios = registros[0].get(indice_doc("inicio_municipio")).unwrap();
        assert!(municipios.contains("CAMPINAS"));
        assert!(municipios.contains("SOROCABA"));
        assert!(
            !municipios.contains("CURITIBA"),
            "max_info=2 deve excluir o menor"
        );
    }

    /// Regressão: sobrescreve o NCM do CT-e incondicionalmente com o NCM válido
    /// do item de maior valor entre todas as NF-es correlacionadas.
    #[test]
    fn ncm_cte_sobrescrito_pelo_item_de_maior_valor_das_nfes() {
        let nfe_maior = chave_ficticia_valida("55", "1");
        let nfe_menor = chave_ficticia_valida("55", "2");
        let cte = chave_ficticia_valida("57", "1");

        // 1) CT-e com NCM vazio, zerado ou já preenchido -> todos recebem o NCM da NF-e de maior valor.
        for (idx, ncm_inicial) in ["", "00000000", "84145110"].iter().enumerate() {
            let (dir, _g) = new_temp_dir(&format!("ncm_sobrescreve_{idx}"));
            let path = dir.join("consolidado.csv");
            escrever(
                &path,
                &[
                    linha(nfe_menor, "200.00", &[("ncm", "39269090")]),
                    linha(nfe_maior, "1000.00", &[("ncm", "84713019")]),
                    linha(
                        cte,
                        "200.00",
                        &[
                            ("chave_de_acesso", &format!("{nfe_menor}, {nfe_maior}")),
                            ("ncm", ncm_inicial),
                        ],
                    ),
                ],
            );
            let r = coletar_resumos(&path).unwrap();
            let o = enriquecer(&path, &r, &Opcoes::default()).unwrap();
            assert_eq!(
                ler_saida(&o.caminho)[2].get(indice_doc("ncm")).unwrap(),
                "84713019",
                "NCM do item de maior valor deve prevalecer (entrada inicial: '{ncm_inicial}')"
            );
        }

        // 2) Se nenhuma NF-e correlacionada tiver NCM válido, preserva o NCM original do CT-e.
        let (dir, _g) = new_temp_dir("ncm_sem_valido");
        let path = dir.join("consolidado.csv");
        escrever(
            &path,
            &[
                linha(nfe_maior, "1000.00", &[("ncm", "00000000")]),
                linha(
                    cte,
                    "200.00",
                    &[("chave_de_acesso", nfe_maior.as_str()), ("ncm", "84145110")],
                ),
            ],
        );
        let r = coletar_resumos(&path).unwrap();
        let o = enriquecer(&path, &r, &Opcoes::default()).unwrap();
        assert_eq!(
            ler_saida(&o.caminho)[1].get(indice_doc("ncm")).unwrap(),
            "84145110"
        );
    }

    /// NCM malformado não é injetado: 8 dígitos e algum não-zero são obrigatórios.
    #[test]
    fn ncm_valido_exige_oito_digitos_e_algum_nao_zero() {
        assert!(ncm_valido("84713019"));
        assert!(ncm_valido(" 84713019 "));
        assert!(!ncm_valido(""));
        assert!(!ncm_valido("00000000"));
        assert!(!ncm_valido("8471301"));
        assert!(!ncm_valido("847130190"));
        assert!(!ncm_valido("8471301A"));

        let (dir, _g) = new_temp_dir("ncm_malformado");
        let path = dir.join("consolidado.csv");
        let nfe = chave_ficticia_valida("55", "1");
        let cte = chave_ficticia_valida("57", "1");
        escrever(
            &path,
            &[
                linha(nfe, "1000.00", &[("ncm", "8471301")]),
                linha(
                    cte,
                    "200.00",
                    &[("chave_de_acesso", nfe.as_str()), ("ncm", "")],
                ),
            ],
        );
        let r = coletar_resumos(&path).unwrap();
        let out = enriquecer(&path, &r, &Opcoes::default()).unwrap();
        assert_eq!(
            ler_saida(&out.caminho)[1].get(indice_doc("ncm")).unwrap(),
            "",
            "NCM de 7 dígitos não pode ser propagado ao CT-e"
        );
    }

    #[test]
    fn ausencia_nao_e_injetada_e_cabecalho_unico() {
        let (dir, _g) = new_temp_dir("ausencia_cabecalho");
        let path = dir.join("consolidado.csv");
        let nfe = chave_ficticia_valida("55", "1");
        let cte = chave_ficticia_valida("57", "1");

        escrever(
            &path,
            &[
                linha(cte, "10.00", &[("cancelada", "Sim")]),
                linha(nfe, "1000.00", &[("numero_di", ""), ("observacoes", "")]),
                linha(
                    cte,
                    "200.00",
                    &[
                        ("chave_de_acesso", nfe.as_str()),
                        ("local_entrega", ""),
                        ("remetente_cnpj1", "00.000.000/0001-01"),
                    ],
                ),
            ],
        );

        let r = coletar_resumos(&path).unwrap();
        let out = enriquecer(&path, &r, &Opcoes::default()).unwrap();
        let texto = std::fs::read_to_string(&out.caminho).unwrap();

        assert!(!texto.contains("[Info do CT-e: ]"));
        assert!(!texto.contains("[Info da NF-e: ]"));
        assert!(texto.contains("[Info do CT-e: 00.000.000/0001-01]"));
        assert_eq!(
            texto
                .lines()
                .filter(|l| l.starts_with("CNPJ do Contribuinte"))
                .count(),
            1,
            "cabeçalho deve aparecer apenas na primeira linha"
        );
        assert_eq!(out.linhas, 3);
        assert_eq!(out.alteradas, 2);
    }

    /// Regressão (mandamento 08): chave isolada sai limpa; lista permanece intacta.
    #[test]
    fn chave_isolada_sem_apostrofos_e_lista_preservada() {
        let (dir, _g) = new_temp_dir("chave_isolada");
        let path = dir.join("consolidado.csv");
        let k1 = chave_ficticia_valida("55", "1");
        let k2 = chave_ficticia_valida("55", "2");
        let isolada = chave_ficticia_valida("55", "3");
        let lista = format!("{k1}, {k2}");

        escrever(
            &path,
            &[
                linha(
                    k1,
                    "100.00",
                    &[("chave_de_acesso", &format!("'{isolada}'"))],
                ),
                linha(k2, "100.00", &[("chave_de_acesso", lista.as_str())]),
            ],
        );

        let r = coletar_resumos(&path).unwrap();
        let out = enriquecer(&path, &r, &Opcoes::default()).unwrap();
        let texto = std::fs::read_to_string(&out.caminho).unwrap();

        assert!(texto.contains(isolada.as_str()));
        assert!(!texto.contains(&format!("'{isolada}'")));
        assert!(texto.contains(&lista));
    }

    #[test]
    fn top_ncms_agrega_itens_ordena_decrescente_e_calcula_percentual() {
        let (dir, _g) = new_temp_dir("top_ncms_ordem");
        let path = dir.join("consolidado.csv");
        let nfe_1 = chave_ficticia_valida("55", "1");
        let nfe_2 = chave_ficticia_valida("55", "2");
        let cte = chave_ficticia_valida("57", "1");

        escrever(
            &path,
            &[
                linha(nfe_1, "500.00", &[("ncm", "84713019")]),
                linha(nfe_1, "180.00", &[("ncm", "84713019")]),
                linha(nfe_1, "220.00", &[("ncm", "84145110")]),
                linha(nfe_2, "100.00", &[("ncm", "39269090")]),
                linha(
                    cte,
                    "50.00",
                    &[("chave_de_acesso", &format!("{nfe_1}, {nfe_2}"))],
                ),
            ],
        );

        let r = coletar_resumos(&path).unwrap();
        let out = enriquecer(&path, &r, &Opcoes::default()).unwrap();
        let registros = ler_saida(&out.caminho);
        let desc_ncm = registros[4].get(indice_doc("descricao_ncm")).unwrap();

        assert_eq!(
            desc_ncm,
            "[Top NCMs: 84713019 = R$ 680.00 (68.00%); 84145110 = R$ 220.00 (22.00%); 39269090 = R$ 100.00 (10.00%)]"
        );
    }

    #[test]
    fn top_ncms_respeita_max_item_e_max_char() {
        let (dir, _g) = new_temp_dir("top_ncms_limites");
        let path = dir.join("consolidado.csv");
        let nfe = chave_ficticia_valida("55", "1");
        let cte = chave_ficticia_valida("57", "1");

        escrever(
            &path,
            &[
                linha(nfe, "680.00", &[("ncm", "84713019")]),
                linha(nfe, "220.00", &[("ncm", "84145110")]),
                linha(nfe, "100.00", &[("ncm", "39269090")]),
                linha(cte, "50.00", &[("chave_de_acesso", nfe.as_str())]),
            ],
        );

        let r = coletar_resumos(&path).unwrap();

        // max_item = 2 corta o 3º NCM mantendo os percentuais reais sobre o total.
        let op_item = Opcoes {
            max_item: 2,
            ..Opcoes::default()
        };
        let out_item = enriquecer(&path, &r, &op_item).unwrap();
        let reg_item = ler_saida(&out_item.caminho);
        assert_eq!(
            reg_item[3].get(indice_doc("descricao_ncm")).unwrap(),
            "[Top NCMs: 84713019 = R$ 680.00 (68.00%); 84145110 = R$ 220.00 (22.00%)]"
        );

        // max_char = 60 cabe apenas o 1º item (42 chars) e não estoura o limite.
        let op_char = Opcoes {
            max_char: 60,
            ..Opcoes::default()
        };
        let out_char = enriquecer(&path, &r, &op_char).unwrap();
        let reg_char = ler_saida(&out_char.caminho);
        let desc = reg_char[3].get(indice_doc("descricao_ncm")).unwrap();
        assert_eq!(desc, "[Top NCMs: 84713019 = R$ 680.00 (68.00%)]");
        assert!(desc.chars().count() <= 60);
    }

    #[test]
    fn fluxo_produz_resumo_com_valor_total() {
        let (dir, _g) = new_temp_dir("fluxo_enriquecer");
        let path = dir.join("consolidado.csv");
        let nfe = chave_ficticia_valida("55", "1");
        let cte_a = chave_ficticia_valida("57", "1");
        let cte_b = chave_ficticia_valida("57", "2");

        escrever(
            &path,
            &[
                linha(
                    nfe,
                    "1000.00",
                    &[("chave_de_acesso", &format!("{cte_a}, {cte_b}"))],
                ),
                linha(
                    cte_a,
                    "200.00",
                    &[("chave_de_acesso", &format!("{nfe}, {cte_b}"))],
                ),
                linha(cte_b, "50.00", &[("chave_de_acesso", cte_a.as_str())]),
            ],
        );

        let r = coletar_resumos(&path).unwrap();
        assert_eq!(r.grafo.nfe_ctes[&nfe], HashSet::from([cte_a, cte_b]));

        let out = enriquecer(&path, &r, &Opcoes::default()).unwrap();
        assert_eq!(out.alteradas, 3);
        let registros = ler_saida(&out.caminho);
        let texto = registros[0].get(indice_doc("chave_de_acesso")).unwrap();
        assert!(texto.contains("2 CTes:"));
        assert!(texto.contains("de valor total = 250.00"));

        let mut rdr = csv::ReaderBuilder::new()
            .delimiter(b';')
            .from_path(&out.caminho)
            .unwrap();
        assert!(validar_colunas_csv(&rdr.headers().unwrap().clone(), &out.caminho).is_ok());
    }

    /// Regressão (B3): item de maior valor com NCM inválido não descarta a NF-e inteira;
    /// vence o maior item com NCM válido entre todas as NF-es correlacionadas.
    #[test]
    fn ncm_cte_escolhe_maior_item_valido_mesmo_com_item_maior_sem_ncm() {
        let (dir, _g) = new_temp_dir("ncm_item_valido");
        let path = dir.join("consolidado.csv");
        let nfe_a = chave_ficticia_valida("55", "1");
        let nfe_b = chave_ficticia_valida("55", "2");
        let cte = chave_ficticia_valida("57", "1");
        escrever(
            &path,
            &[
                linha(nfe_a, "1000.00", &[("ncm", "")]),
                linha(nfe_a, "900.00", &[("ncm", "84713019")]),
                linha(nfe_b, "500.00", &[("ncm", "39269090")]),
                linha(
                    cte,
                    "200.00",
                    &[("chave_de_acesso", &format!("{nfe_a}, {nfe_b}"))],
                ),
            ],
        );
        let r = coletar_resumos(&path).unwrap();
        let s = &r.nfes[&nfe_a];
        assert!((s.item_valor_maximo - 1000.0).abs() < 1e-9);
        assert!((s.ncm_valor_maximo - 900.0).abs() < 1e-9);
        assert_eq!(s.ncm, "84713019");
        let out = enriquecer(&path, &r, &Opcoes::default()).unwrap();
        let registros = ler_saida(&out.caminho);
        assert_eq!(registros[3].get(indice_doc("ncm")).unwrap(), "84713019");
        let desc = registros[3].get(indice_doc("descricao_ncm")).unwrap();
        assert!(desc.starts_with("[Top NCMs: 84713019 = R$ 900.00 (64.29%)"));
    }

    /// Empate de valor entre itens válidos mantém a ordem determinística de `docs`.
    #[test]
    fn ncm_cte_empate_de_valor_mantem_ordem_deterministica() {
        let (dir, _g) = new_temp_dir("ncm_empate");
        let path = dir.join("consolidado.csv");
        let nfe_1 = chave_ficticia_valida("55", "1");
        let nfe_2 = chave_ficticia_valida("55", "2");
        let cte = chave_ficticia_valida("57", "1");
        escrever(
            &path,
            &[
                linha(nfe_2, "500.00", &[("ncm", "39269090")]),
                linha(nfe_1, "500.00", &[("ncm", "84713019")]),
                linha(
                    cte,
                    "200.00",
                    &[("chave_de_acesso", &format!("{nfe_1}, {nfe_2}"))],
                ),
            ],
        );
        let r = coletar_resumos(&path).unwrap();
        let out = enriquecer(&path, &r, &Opcoes::default()).unwrap();
        assert_eq!(
            ler_saida(&out.caminho)[2].get(indice_doc("ncm")).unwrap(),
            "84713019",
            "empate resolve pela ordem de docs (menor chave)"
        );
    }
}
