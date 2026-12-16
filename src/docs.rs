//! Retenção paralela e consolidação dos CSVs de Documentos Fiscais.
//!
//! Lê somente as colunas 1 (chave própria) e 2 (chaves correlacionadas) do CSV de
//! CT-es para montar o grafo; retém linhas dos dois CSVs e consolida sem duplicatas.
//! Os campos originais são copiados sem alteração: a higienização é do `read-xml`.

use rayon::prelude::*;
use std::{
    collections::HashSet,
    fs::{self, File, OpenOptions},
    io::BufWriter,
    ops::ControlFlow,
    path::{Path, PathBuf},
};

use crate::{
    ARQUIVO_CTES, CABECALHO_DOC, COL_CHAVE, COL_CHAVE_ACESSO, Chave, Config, MapaChaves, ModeloDoc,
    SpedError, SpedResult, TipoDeArquivo, contem_chave, fmt_milhares,
    utils::{
        abrir_bufreader, build_csv_reader, imprimir_cabecalho_verbose, validar_cabecalho_basico,
    },
    visitar_chaves,
};

/// Estatísticas de um arquivo de Documentos Fiscais.
#[derive(Debug)]
pub struct CsvArquivoStats {
    pub caminho: PathBuf,
    pub itens_lidos: usize,
    pub linhas_retidas: usize,
}

/// Resultado da retenção sobre todos os CSVs.
#[derive(Debug, Default)]
pub struct DocsResumo {
    pub chaves_encontradas: HashSet<Chave>,
    pub arquivos: Vec<CsvArquivoStats>,
    pub total_itens_lidos: usize,
    pub total_linhas_retidas: usize,
}

/// Resultado da consolidação sem duplicatas.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct MergeResumo {
    pub registros_dados: usize,
    pub duplicatas_removidas: usize,
    pub tamanho_bytes: u64,
}

/// Correlações extraídas das colunas 1 e 2 do CSV de CT-es.
#[derive(Debug, Default)]
pub struct Correlacoes {
    /// CT-e -> NF-es citadas na coluna 2.
    pub cte_nfes: MapaChaves,
    /// CT-e <-> CT-es citados na coluna 2 (complementar, subcontratação, anulação).
    pub cte_cte: MapaChaves,
}

fn inserir_aresta(mapa: &mut MapaChaves, de: Chave, para: Chave) {
    mapa.entry(de).or_default().insert(para);
}

/// Posições das colunas 1 (chave própria) e 2 (chaves correlacionadas).
fn indices_chaves(headers: &csv::StringRecord, path: &Path) -> SpedResult<(usize, usize)> {
    let achar = |nome: &str| -> SpedResult<usize> {
        headers.iter().position(|col| col == nome).ok_or_else(|| {
            SpedError::MissingEssentialColumn {
                arquivo: path.to_path_buf(),
                coluna: nome.to_string(),
                tipo: TipoDeArquivo::DocFiscais,
            }
        })
    };
    Ok((achar(COL_CHAVE)?, achar(COL_CHAVE_ACESSO)?))
}

/// Cada chave da coluna 2 é correlata à chave (modelo 57) da coluna 1.
/// Devolve quantas chaves foram ignoradas (fora de 55/57 ou com DV inválido).
pub(crate) fn registrar_correlacoes(
    col1: &str,
    col2: &str,
    correlacoes: &mut Correlacoes,
) -> usize {
    let Some(cte) = Chave::new(col1) else {
        return 0;
    };
    if !cte.valida_modelo(&ModeloDoc::Cte57) {
        return 1;
    }

    let mut ignoradas = 0;
    visitar_chaves(col2, |chave| {
        if chave.valida_modelo(&ModeloDoc::Cte57) {
            if chave != cte {
                inserir_aresta(&mut correlacoes.cte_cte, cte, chave);
                inserir_aresta(&mut correlacoes.cte_cte, chave, cte);
            }
        } else if chave.valida_modelo(&ModeloDoc::Nfe55) {
            inserir_aresta(&mut correlacoes.cte_nfes, cte, chave);
        } else {
            ignoradas += 1;
        }
        ControlFlow::Continue(())
    });
    ignoradas
}

/// Lê o CSV de CT-es (se existir) e constrói as correlações das colunas 1 e 2.
pub fn carregar_correlacoes(config: &Config) -> SpedResult<Correlacoes> {
    let mut correlacoes = Correlacoes::default();

    let Some(path) = config.arquivo_ctes() else {
        println!("  Sem {ARQUIVO_CTES}: nenhuma correlação CT-e carregada.");
        return Ok(correlacoes);
    };

    let mut rdr = build_csv_reader(path, b';')?;
    let headers = rdr.headers()?.clone();
    validar_colunas_csv(&headers, path)?;
    let (col1, col2) = indices_chaves(&headers, path)?;

    let mut record = csv::StringRecord::new();
    let mut count = 0usize;
    let mut ignoradas = 0usize;

    while rdr
        .read_record(&mut record)
        .map_err(|e| SpedError::from_csv(e, path.to_path_buf(), count + 2))?
    {
        count += 1;
        ignoradas += registrar_correlacoes(
            record.get(col1).unwrap_or_default(),
            record.get(col2).unwrap_or_default(),
            &mut correlacoes,
        );
    }

    let total = |mapa: &MapaChaves| fmt_milhares(mapa.values().map(HashSet::len).sum());
    println!(
        "  <{}>: {} CT-es -> {} NF-es | {} CT-es -> {} CT-es correlacionados",
        path.display(),
        fmt_milhares(correlacoes.cte_nfes.len()),
        total(&correlacoes.cte_nfes),
        fmt_milhares(correlacoes.cte_cte.len()),
        total(&correlacoes.cte_cte),
    );
    if ignoradas > 0 {
        println!(
            "  Ignorada(s) {} chave(s) fora de 55/57 ou com DV inválido em <{}>.",
            fmt_milhares(ignoradas),
            path.display()
        );
    }

    Ok(correlacoes)
}

/// Exige as 56 colunas do leiaute na ordem exata.
pub fn validar_colunas_csv(headers: &csv::StringRecord, path: &Path) -> SpedResult<()> {
    let esperadas = &*CABECALHO_DOC;
    if headers.len() == esperadas.len()
        && headers
            .iter()
            .zip(esperadas.iter())
            .all(|(a, b)| a == b.as_str())
    {
        return Ok(());
    }

    let vistas = validar_cabecalho_basico(headers, path)?;
    let esperadas_set: HashSet<&str> = esperadas.iter().map(String::as_str).collect();
    let ausentes: Vec<&str> = esperadas
        .iter()
        .map(String::as_str)
        .filter(|c| !vistas.contains(c))
        .collect();
    let extras: Vec<&str> = headers
        .iter()
        .filter(|c| !esperadas_set.contains(c))
        .collect();

    if !ausentes.is_empty() || !extras.is_empty() || headers.len() != esperadas.len() {
        return Err(SpedError::InvalidHeader {
            arquivo: path.to_path_buf(),
            detalhe: format!(
                "Esperado: {} colunas, encontrado: {}. Ausentes: {:?}. Inesperadas: {:?}.",
                esperadas.len(),
                headers.len(),
                ausentes,
                extras
            ),
        });
    }

    for (i, (encontrada, esperada)) in headers.iter().zip(esperadas.iter()).enumerate() {
        if encontrada != esperada.as_str() {
            return Err(SpedError::InvalidHeader {
                arquivo: path.to_path_buf(),
                detalhe: format!(
                    "Ordem das colunas diverge na posição {} (1-based): esperado '{}', encontrado '{}'.",
                    i + 1,
                    esperada,
                    encontrada
                ),
            });
        }
    }
    Ok(())
}

struct TempFilesCleanup<'a>(&'a Config);

impl Drop for TempFilesCleanup<'_> {
    fn drop(&mut self) {
        for path in &self.0.arquivos_csv {
            let _ = fs::remove_file(self.0.temp_path(path));
        }
    }
}

/// Retém em paralelo as linhas dos CSVs que interessam ao filtro e grava temporários.
pub fn processar_arquivos_csv(config: &Config, filtro: &HashSet<Chave>) -> SpedResult<DocsResumo> {
    executar_leitura_csvs(config, filtro, true)
}

/// Apenas apura as chaves do filtro encontradas na Coluna 1, sem gravar arquivos temporários.
pub fn coletar_chaves_encontradas(
    config: &Config,
    filtro: &HashSet<Chave>,
) -> SpedResult<DocsResumo> {
    executar_leitura_csvs(config, filtro, false)
}

fn executar_leitura_csvs(
    config: &Config,
    filtro: &HashSet<Chave>,
    gravar_temp: bool,
) -> SpedResult<DocsResumo> {
    let resultados = config
        .arquivos_csv
        .par_iter()
        .map(|path| process_single_csv(path, config, filtro, gravar_temp))
        .collect::<SpedResult<Vec<(HashSet<Chave>, CsvArquivoStats)>>>();

    let resultados = match resultados {
        Ok(res) => res,
        Err(err) => {
            if gravar_temp {
                let _cleanup = TempFilesCleanup(config);
            }
            return Err(err);
        }
    };

    let mut resumo = DocsResumo::default();
    for (chaves, stats) in resultados {
        resumo.total_itens_lidos += stats.itens_lidos;
        resumo.total_linhas_retidas += stats.linhas_retidas;
        resumo.arquivos.push(stats);
        resumo.chaves_encontradas.extend(chaves);
    }

    let largura = resumo
        .arquivos
        .iter()
        .map(|a| a.caminho.display().to_string().len())
        .max()
        .unwrap_or_default()
        .max(5);

    for arq in &resumo.arquivos {
        if gravar_temp {
            println!(
                "  {:<largura$} : {:>9} itens lidos -> {:>9} retidos",
                arq.caminho.display(),
                fmt_milhares(arq.itens_lidos),
                fmt_milhares(arq.linhas_retidas),
            );
        } else {
            println!(
                "  {:<largura$} : {:>9} itens lidos",
                arq.caminho.display(),
                fmt_milhares(arq.itens_lidos),
            );
        }
    }
    if gravar_temp {
        println!(
            "  {:<largura$} : {:>9} itens lidos -> {:>9} retidos
",
            "Total",
            fmt_milhares(resumo.total_itens_lidos),
            fmt_milhares(resumo.total_linhas_retidas),
        );
    } else {
        println!(
            "  {:<largura$} : {:>9} itens lidos
",
            "Total",
            fmt_milhares(resumo.total_itens_lidos),
        );
    }

    Ok(resumo)
}

fn process_single_csv(
    path: &Path,
    config: &Config,
    filtro: &HashSet<Chave>,
    gravar_temp: bool,
) -> SpedResult<(HashSet<Chave>, CsvArquivoStats)> {
    let mut rdr = build_csv_reader(path, b';')?;
    let headers = rdr.headers()?.clone();
    validar_colunas_csv(&headers, path)?;

    if config.verbose {
        imprimir_cabecalho_verbose(&headers, TipoDeArquivo::DocFiscais, path);
    }
    let (col1, col2) = indices_chaves(&headers, path)?;

    let mut wtr = if gravar_temp {
        let temp_path = config.temp_path(path);
        let mut writer = csv::WriterBuilder::new()
            .delimiter(b';')
            .has_headers(false)
            .quote_style(csv::QuoteStyle::Necessary)
            .double_quote(true)
            .from_writer(BufWriter::with_capacity(
                1024 * 1024,
                File::create(&temp_path)?,
            ));
        if config.arquivos_csv.first().map(PathBuf::as_path) == Some(path) {
            writer.write_record(&headers)?;
        }
        Some(writer)
    } else {
        None
    };

    let mut record = csv::StringRecord::new();
    let mut encontradas = HashSet::new();
    let mut count = 0usize;
    let mut linhas_retidas = 0usize;

    while rdr
        .read_record(&mut record)
        .map_err(|e| SpedError::from_csv(e, path.to_path_buf(), count + 2))?
    {
        count += 1;

        let match_col1 = record
            .get(col1)
            .and_then(Chave::new)
            .filter(|chave| filtro.contains(chave));

        if let Some(chave) = match_col1 {
            encontradas.insert(chave);
        }

        if let Some(writer) = wtr.as_mut() {
            let match_col2 =
                match_col1.is_none() && record.get(col2).is_some_and(|s| contem_chave(s, filtro));
            if match_col1.is_some() || match_col2 {
                linhas_retidas += 1;
                // Campos originais preservados byte a byte.
                writer.write_byte_record(record.as_byte_record())?;
            }
        }
    }

    if let Some(mut writer) = wtr {
        writer.flush()?;
    }

    Ok((
        encontradas,
        CsvArquivoStats {
            caminho: path.to_path_buf(),
            itens_lidos: count,
            linhas_retidas,
        },
    ))
}

/// Consolida os temporários sem duplicatas (BLAKE3) e sem sobrescrever o destino.
pub fn mesclar_arquivos_temporarios(config: &Config) -> SpedResult<MergeResumo> {
    let _cleanup = TempFilesCleanup(config);

    let destino = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&config.target)?;
    let mut wtr = csv::WriterBuilder::new()
        .delimiter(b';')
        .has_headers(false)
        .quote_style(csv::QuoteStyle::Necessary)
        .double_quote(true)
        .from_writer(BufWriter::with_capacity(1024 * 1024, destino));

    let mut vistos: HashSet<blake3::Hash> = HashSet::new();
    let mut record = csv::ByteRecord::new();
    let mut total_lidos = 0usize;
    let mut total_escritos = 0usize;

    for path in &config.arquivos_csv {
        let temp_path = config.temp_path(path);
        {
            let mut rdr = csv::ReaderBuilder::new()
                .delimiter(b';')
                .has_headers(false)
                .from_reader(abrir_bufreader(&temp_path)?);

            while rdr.read_byte_record(&mut record)? {
                total_lidos += 1;
                let mut hasher = blake3::Hasher::new();
                for campo in &record {
                    hasher.update(&(campo.len() as u64).to_le_bytes());
                    hasher.update(campo);
                }
                if vistos.insert(hasher.finalize()) {
                    wtr.write_byte_record(&record)?;
                    total_escritos += 1;
                }
            }
        }
        if temp_path.exists() {
            fs::remove_file(&temp_path)?;
        }
    }
    wtr.flush()?;

    Ok(MergeResumo {
        registros_dados: if config.arquivos_csv.is_empty() {
            0
        } else {
            total_escritos.saturating_sub(1)
        },
        duplicatas_removidas: total_lidos.saturating_sub(total_escritos),
        tamanho_bytes: fs::metadata(&config.target)?.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ARQUIVO_NFES, Grafo,
        comum::{
            cabecalho_doc, chave_ficticia_valida, escrever_csv, indice_doc, linha_doc, mock_config,
            new_temp_dir,
        },
    };

    fn config_com_ctes(dir: &Path, linhas: &[(Chave, &str)]) -> Config {
        let path = dir.join(ARQUIVO_CTES);
        let registros: Vec<Vec<String>> = linhas
            .iter()
            .map(|&(chave, correlatas)| {
                linha_doc(&[("chave", chave.as_str()), ("chave_de_acesso", correlatas)])
            })
            .collect();
        escrever_csv(
            &path,
            b';',
            csv::QuoteStyle::Necessary,
            &cabecalho_doc(),
            &registros,
        );
        mock_config(dir, dir.join("efd.csv"), vec![path])
    }

    #[test]
    fn validar_colunas_csv_aceita_layout_e_rejeita_desvios() {
        let path = Path::new("doc.csv");
        let esperadas = cabecalho_doc();
        let ok: csv::StringRecord = esperadas.iter().copied().collect();
        assert!(validar_colunas_csv(&ok, path).is_ok());

        assert!(validar_colunas_csv(&csv::StringRecord::new(), path).is_err());

        let mut trocada = esperadas.clone();
        trocada.swap(0, 1);
        let rec: csv::StringRecord = trocada.into_iter().collect();
        assert!(matches!(
            validar_colunas_csv(&rec, path),
            Err(SpedError::InvalidHeader { ref detalhe, .. })
                if detalhe.contains("Ordem das colunas diverge na posição 1")
        ));

        let curta: csv::StringRecord = esperadas[..55].iter().copied().collect();
        assert!(matches!(
            validar_colunas_csv(&curta, path),
            Err(SpedError::InvalidHeader { ref detalhe, .. }) if detalhe.contains("Ausentes")
        ));
    }

    #[test]
    fn rejeita_linha_com_colunas_desiguais() {
        let (dir, _guard) = new_temp_dir("linha_desigual");
        let path = dir.join(ARQUIVO_NFES);
        let headers = cabecalho_doc();
        let curta = vec!["val"; headers.len() - 1];
        fs::write(
            &path,
            format!("{}\n{}\n", headers.join(";"), curta.join(";")),
        )
        .unwrap();

        let cfg = mock_config(&dir, dir.join("efd.csv"), vec![path.clone()]);
        assert!(matches!(
            processar_arquivos_csv(&cfg, &HashSet::new()),
            Err(SpedError::ColumnCount {
                linha: 2,
                esperado: 56,
                encontrado: 55,
                ..
            })
        ));
        assert!(!cfg.temp_path(&path).exists());
    }

    /// Regressão (mandamento 08): retenção pela coluna 2 e chave própria sem apóstrofos.
    #[test]
    fn retencao_pela_coluna2_e_chave_limpa() {
        let (dir, _guard) = new_temp_dir("coluna2");
        let cte_1 = chave_ficticia_valida("57", "1");
        let cte_2 = chave_ficticia_valida("57", "2");
        let nfe_alvo = chave_ficticia_valida("55", "101");
        let nfe_fora = chave_ficticia_valida("55", "999");

        let path = dir.join(ARQUIVO_CTES);
        escrever_csv(
            &path,
            b';',
            csv::QuoteStyle::Necessary,
            &cabecalho_doc(),
            &[
                linha_doc(&[
                    ("chave", cte_1.as_str()),
                    ("chave_de_acesso", nfe_alvo.as_str()),
                ]),
                linha_doc(&[
                    ("chave", cte_2.as_str()),
                    ("chave_de_acesso", nfe_fora.as_str()),
                ]),
            ],
        );

        let cfg = mock_config(&dir, dir.join("efd.csv"), vec![path]);
        let docs = processar_arquivos_csv(&cfg, &HashSet::from([nfe_alvo])).unwrap();
        assert!(docs.chaves_encontradas.is_empty());
        assert_eq!(docs.total_linhas_retidas, 1);

        mesclar_arquivos_temporarios(&cfg).unwrap();
        let mut rdr = csv::ReaderBuilder::new()
            .delimiter(b';')
            .from_path(&cfg.target)
            .unwrap();
        let linha = rdr.records().next().unwrap().unwrap();
        assert_eq!(
            Chave::from_raw(linha.get(indice_doc("chave")).unwrap()),
            Some(cte_1)
        );
    }

    #[test]
    fn merge_deduplica_e_nao_sobrescreve_destino() {
        let (dir, _guard) = new_temp_dir("merge");
        let nfe = chave_ficticia_valida("55", "1");
        let registro = linha_doc(&[("chave", nfe.as_str())]);
        let csv1 = dir.join(ARQUIVO_CTES);
        let csv2 = dir.join(ARQUIVO_NFES);
        for path in [&csv1, &csv2] {
            escrever_csv(
                path,
                b';',
                csv::QuoteStyle::Necessary,
                &cabecalho_doc(),
                std::slice::from_ref(&registro),
            );
        }

        let cfg = mock_config(&dir, dir.join("efd.csv"), vec![csv1.clone(), csv2.clone()]);
        let docs = processar_arquivos_csv(&cfg, &HashSet::from([nfe])).unwrap();
        assert_eq!(docs.total_linhas_retidas, 2);

        let merge = mesclar_arquivos_temporarios(&cfg).unwrap();
        assert_eq!(merge.registros_dados, 1);
        assert_eq!(merge.duplicatas_removidas, 1);
        assert!(!cfg.temp_path(&csv1).exists());

        let cfg2 = mock_config(&dir, dir.join("efd.csv"), vec![csv1]);
        processar_arquivos_csv(&cfg2, &HashSet::from([nfe])).unwrap();
        assert!(matches!(
            mesclar_arquivos_temporarios(&cfg2),
            Err(SpedError::Io(ref e)) if e.kind() == std::io::ErrorKind::AlreadyExists
        ));
    }

    #[test]
    fn carregar_correlacoes_layout_read_xml() {
        let (dir, _guard) = new_temp_dir("correlacoes");
        let cte_1 = chave_ficticia_valida("57", "1");
        let cte_2 = chave_ficticia_valida("57", "2");
        let cte_3 = chave_ficticia_valida("57", "3");
        let nfe_a = chave_ficticia_valida("55", "10");
        let nfe_b = chave_ficticia_valida("55", "20");
        let nfce = chave_ficticia_valida("65", "30");

        let cfg = config_com_ctes(
            &dir,
            &[
                (cte_1, &format!("{nfe_a}, {nfe_b}, {cte_2}, {nfce}")),
                (cte_2, &format!("{cte_1}, {nfe_a}")),
                (cte_3, ""),
            ],
        );
        let c = carregar_correlacoes(&cfg).unwrap();
        assert_eq!(c.cte_nfes[&cte_1], HashSet::from([nfe_a, nfe_b]));
        assert_eq!(c.cte_nfes[&cte_2], HashSet::from([nfe_a]));
        assert_eq!(c.cte_cte[&cte_1], HashSet::from([cte_2]));
        assert!(!c.cte_cte.contains_key(&cte_3));
    }

    #[test]
    fn registrar_correlacoes_conta_chaves_ignoradas() {
        let cte = chave_ficticia_valida("57", "1");
        let cte_2 = chave_ficticia_valida("57", "2");
        let nfe = chave_ficticia_valida("55", "3");
        let nfce = chave_ficticia_valida("65", "4");
        let dv_errado = |k: Chave| {
            let s = k.as_str();
            let ultimo = if s.ends_with('0') { '1' } else { '0' };
            Chave::new(&format!("{}{ultimo}", &s[..43])).unwrap()
        };

        let mut c = Correlacoes::default();
        let col2 = format!("{cte}, {cte_2}, {nfe}, {nfce}, {}", dv_errado(nfe));
        assert_eq!(registrar_correlacoes(cte.as_str(), &col2, &mut c), 2);
        assert_eq!(registrar_correlacoes("", nfe.as_str(), &mut c), 0);
        assert_eq!(
            registrar_correlacoes(dv_errado(cte).as_str(), nfe.as_str(), &mut c),
            1
        );
        assert_eq!(registrar_correlacoes(nfe.as_str(), cte.as_str(), &mut c), 1);
        assert_eq!(c.cte_nfes.len(), 1);
        assert_eq!(c.cte_cte.len(), 2);
    }

    #[test]
    fn transitividade_cte_cte_propaga_nfes() {
        let (dir, _guard) = new_temp_dir("transitividade");
        let a = chave_ficticia_valida("57", "1");
        let b = chave_ficticia_valida("57", "2");
        let c = chave_ficticia_valida("57", "3");
        let nfe = chave_ficticia_valida("55", "100");

        let cfg = config_com_ctes(&dir, &[(a, &format!("{b}, {nfe}")), (b, c.as_str())]);
        let Correlacoes { cte_nfes, cte_cte } = carregar_correlacoes(&cfg).unwrap();
        let grafo = Grafo::new(cte_nfes, &cte_cte);
        assert!(grafo.cte_nfes[&c].contains(&nfe));
        assert_eq!(grafo.nfe_ctes[&nfe].len(), 3);
    }

    /// NF-e irmã é retida pela coluna 2, mas não conta como encontrada.
    #[test]
    fn coletar_chaves_encontradas_nao_cria_temporarios_e_bate_com_processar() {
        let (dir, _guard) = new_temp_dir("coletar_sem_temp");
        let nfe = chave_ficticia_valida("55", "10");
        let cte = chave_ficticia_valida("57", "20");

        let path_ctes = dir.join(ARQUIVO_CTES);
        escrever_csv(
            &path_ctes,
            b';',
            csv::QuoteStyle::Necessary,
            &cabecalho_doc(),
            &[linha_doc(&[
                ("chave", cte.as_str()),
                ("chave_de_acesso", nfe.as_str()),
            ])],
        );

        let cfg = mock_config(&dir, dir.join("efd.csv"), vec![path_ctes.clone()]);
        let filtro = HashSet::from([nfe, cte]);
        let apenas = coletar_chaves_encontradas(&cfg, &filtro).unwrap();

        assert_eq!(apenas.chaves_encontradas, HashSet::from([cte]));
        assert_eq!(apenas.total_itens_lidos, 1);
        assert_eq!(apenas.total_linhas_retidas, 0);
        assert!(!cfg.temp_path(&path_ctes).exists());
        assert!(!cfg.target.exists());
    }

    #[test]
    fn linha_irma_retida_nao_conta_como_encontrada() {
        let (dir, _guard) = new_temp_dir("linha_irma");
        let cte = chave_ficticia_valida("57", "1");
        let alvo = chave_ficticia_valida("55", "10");
        let irma = chave_ficticia_valida("55", "20");

        let path_nfes = dir.join(ARQUIVO_NFES);
        let linha =
            |k: Chave| linha_doc(&[("chave", k.as_str()), ("chave_de_acesso", cte.as_str())]);
        escrever_csv(
            &path_nfes,
            b';',
            csv::QuoteStyle::Necessary,
            &cabecalho_doc(),
            &[linha(alvo), linha(irma)],
        );

        let mut cfg = config_com_ctes(&dir, &[(cte, &format!("{alvo}, {irma}"))]);
        cfg.arquivos_csv.push(path_nfes);
        let docs = processar_arquivos_csv(&cfg, &HashSet::from([cte, alvo])).unwrap();
        assert_eq!(docs.chaves_encontradas, HashSet::from([cte, alvo]));
        assert_eq!(docs.total_linhas_retidas, 3);
    }
}
