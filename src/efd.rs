//! Leitura da EFD Contribuições, saneamento de dígito verificador e chaves faltantes.
//!
//! A EFD é a fonte da verdade para o universo de auditoria: dela saem as chaves
//! diretas; o grafo (alimentado pelo XML) acrescenta as correlacionadas.

use std::{
    collections::{BTreeMap, HashSet},
    fs::{self, File},
    io::{self, BufWriter, Write},
    path::Path,
};

use crate::{
    CABECALHO_EFD, COL_CHAVE, COL_CHAVE_ACESSO, COL_CHAVE_EFD, Chave, Grafo, ModeloDoc, SpedError,
    SpedResult, TipoDeArquivo,
    utils::{build_csv_reader, fmt_milhares, validar_cabecalho_basico},
};

/// Chaves lidas da EFD: diretas (escrituradas) e totais (diretas + correlacionadas).
#[derive(Debug, Default)]
pub struct EfdResumo {
    pub linhas_lidas: usize,
    pub chaves_diretas: HashSet<Chave>,
    pub chaves_totais: HashSet<Chave>,
}

impl EfdResumo {
    /// Remove chaves de modelo 55/57 com DV inválido e mantém `chaves_diretas` sincronizado.
    pub fn sanear(&mut self, dir: &Path) -> SpedResult<()> {
        sanear_chaves_invalidas(&mut self.chaves_totais, dir)?;
        self.chaves_diretas
            .retain(|chave| self.chaves_totais.contains(chave));
        Ok(())
    }
}

/// Exige TODAS as 42 colunas do leiaute da EFD, em qualquer ordem.
pub fn validar_colunas_efd(headers: &csv::StringRecord, path: &Path) -> SpedResult<()> {
    let vistas = validar_cabecalho_basico(headers, path)?;
    if let Some(ausente) = CABECALHO_EFD
        .iter()
        .find(|nome| !vistas.contains(nome.as_str()))
    {
        return Err(SpedError::MissingEssentialColumn {
            arquivo: path.to_path_buf(),
            coluna: ausente.clone(),
            tipo: TipoDeArquivo::EfdContrib,
        });
    }
    Ok(())
}

/// Le o CSV da EFD (delimitador `|`) e expande cada chave pelo grafo de correlacoes.
pub fn ler_efd(path: &Path, grafo: &Grafo) -> SpedResult<EfdResumo> {
    let mut rdr = build_csv_reader(path, b'|')?;
    let headers = rdr.headers()?.clone();
    validar_colunas_efd(&headers, path)?;

    let idx = headers
        .iter()
        .position(|coluna| coluna == COL_CHAVE_EFD)
        .ok_or_else(|| SpedError::MissingEssentialColumn {
            arquivo: path.to_path_buf(),
            coluna: COL_CHAVE_EFD.to_string(),
            tipo: TipoDeArquivo::EfdContrib,
        })?;

    let mut resumo = EfdResumo::default();
    let mut record = csv::StringRecord::new();

    while rdr
        .read_record(&mut record)
        .map_err(|e| SpedError::from_csv(e, path.to_path_buf(), resumo.linhas_lidas + 2))?
    {
        resumo.linhas_lidas += 1;
        if let Some(chave) = record.get(idx).and_then(Chave::new) {
            grafo.adicionar_correlacionadas(chave, &mut resumo.chaves_totais);
            if resumo.chaves_diretas.insert(chave) {
                resumo.chaves_totais.insert(chave);
            }
        }
    }

    Ok(resumo)
}

/// Remove do filtro as chaves de modelo 55/57 com DV inválido, gravando-as em disco.
///
/// Chaves de outros modelos nunca são descartadas: a EFD é a fonte da verdade.
pub fn sanear_chaves_invalidas(chaves: &mut HashSet<Chave>, dir: &Path) -> SpedResult<()> {
    let path_nfe = dir.join("chaves_invalidas-nfe.txt");
    let path_cte = dir.join("chaves_invalidas-cte.txt");
    let mut w_nfe = BufWriter::new(File::create(&path_nfe)?);
    let mut w_cte = BufWriter::new(File::create(&path_cte)?);
    let (mut n_nfe, mut n_cte) = (0usize, 0usize);
    let mut erro_io: Option<io::Error> = None;

    chaves.retain(|chave| match chave.modelo() {
        ModeloDoc::Nfe55 if !chave.dv_valido() => {
            n_nfe += 1;
            if let Err(e) = writeln!(w_nfe, "{chave}")
                && erro_io.is_none()
            {
                erro_io = Some(e);
            }
            false
        }
        ModeloDoc::Cte57 if !chave.dv_valido() => {
            n_cte += 1;
            if let Err(e) = writeln!(w_cte, "{chave}")
                && erro_io.is_none()
            {
                erro_io = Some(e);
            }
            false
        }
        _ => true,
    });

    if let Some(e) = erro_io {
        return Err(SpedError::Io(e));
    }
    w_nfe.flush()?;
    w_cte.flush()?;

    finalizar_auditoria(n_nfe, &path_nfe, "NF-e")?;
    finalizar_auditoria(n_cte, &path_cte, "CT-e")?;
    if n_nfe == 0 && n_cte == 0 {
        println!(
            "  Integridade validada: todas as chaves NF-e/CT-e possuem dígito verificador correto."
        );
    }
    Ok(())
}

fn finalizar_auditoria(quantidade: usize, path: &Path, rotulo: &str) -> SpedResult<()> {
    if quantidade > 0 {
        println!(
            "  {} chave(s) de {rotulo} com DV inválido: <{}>",
            fmt_milhares(quantidade),
            path.display()
        );
    } else {
        fs::remove_file(path)?;
    }
    Ok(())
}

fn nome_modelo(modelo: &ModeloDoc) -> &str {
    let desc = modelo.descricao();
    if desc.is_empty() { modelo.code() } else { desc }
}

/// Agrupa as chaves pelo [`ModeloDoc`], em ordem crescente do catálogo.
pub fn agrupar_por_modelo(chaves: &HashSet<Chave>) -> BTreeMap<ModeloDoc, Vec<Chave>> {
    let mut grupos: BTreeMap<ModeloDoc, Vec<Chave>> = BTreeMap::new();
    for chave in chaves {
        grupos.entry(chave.modelo()).or_default().push(*chave);
    }
    grupos
}

/// Exibe os critérios de retenção e correlação adotados na etapa de Documentos Fiscais.
pub fn exibir_orientacoes_auditoria() {
    println!("  Colunas de pesquisa nos Documentos Fiscais:");
    println!("    Coluna 1 (chave própria)      : '{COL_CHAVE}'");
    println!("    Coluna 2 (chave referenciada) : '{COL_CHAVE_ACESSO}'");
    println!("  Critérios de retenção:");
    println!("    a) Chave do filtro presente na Coluna 1 dos Documentos Fiscais.");
    println!("    b) Chave do filtro presente na Coluna 2 (correlação extraída dos XML).");
    println!(
        "    Uma chave só é considerada encontrada se constar na Coluna 1.
"
    );
}

/// Imprime resumo quantitativo por modelo e, opcionalmente, todas as chaves ordenadas.
pub fn imprimir_informacao_segregada(chaves: &HashSet<Chave>, nome: &str, exibir_chaves: bool) {
    let grupos = agrupar_por_modelo(chaves);
    println!("  {nome}:");
    if grupos.is_empty() {
        println!(
            "    Nenhuma chave encontrada.
"
        );
        return;
    }

    let largura = grupos
        .keys()
        .map(|modelo| nome_modelo(modelo).chars().count())
        .max()
        .unwrap_or_default()
        .max(9);

    println!(
        "    {:<6} | {:<largura$} | {:>10} | {:>10}",
        "Modelo", "Documento", "Quantidade", "Acumulado"
    );
    let mut acumulado = 0usize;
    for (modelo, grupo) in &grupos {
        acumulado += grupo.len();
        println!(
            "    {:^6} | {:<largura$} | {:>10} | {:>10}",
            modelo.code(),
            nome_modelo(modelo),
            fmt_milhares(grupo.len()),
            fmt_milhares(acumulado)
        );
    }

    if exibir_chaves {
        let mut ordenadas: Vec<Chave> = grupos.into_values().flatten().collect();
        ordenadas.sort_unstable();
        println!(
            "
  Detalhamento das chaves ({nome}):"
        );
        for chave in ordenadas {
            println!("    -> {chave}");
        }
    }
    println!();
}

/// Chaves do filtro que não constam como encontradas nos Documentos Fiscais.
pub fn chaves_faltantes(filtro: &HashSet<Chave>, encontradas: &HashSet<Chave>) -> HashSet<Chave> {
    filtro.difference(encontradas).copied().collect()
}

/// Imprime a cobertura por modelo e devolve as chaves faltantes.
pub fn imprimir_cobertura(
    filtro: &HashSet<Chave>,
    diretas: &HashSet<Chave>,
    encontradas: &HashSet<Chave>,
) -> HashSet<Chave> {
    let faltantes = chaves_faltantes(filtro, encontradas);
    let grupos = agrupar_por_modelo(filtro);
    if grupos.is_empty() {
        println!("  Nenhuma chave na EFD Contribuições para cruzar.");
        return faltantes;
    }

    let largura = grupos
        .keys()
        .map(|modelo| nome_modelo(modelo).chars().count())
        .max()
        .unwrap_or_default()
        .max(9);

    println!(
        "  {:<6} | {:<largura$} | {:>10} | {:>10} | {:>9} | {:>9}",
        "Modelo", "Documento", "EFD", "Docs", "Faltantes", "Cobertura"
    );

    for (modelo, chaves) in &grupos {
        let total = chaves.len();
        let ausentes = chaves.iter().filter(|&c| faltantes.contains(c)).count();
        let achadas = total - ausentes;
        let cobertura = if ausentes == 0 {
            "100.00%".to_string()
        } else {
            format!("{:.2}%", (achadas as f64 / total as f64 * 100.0).min(99.99))
        };
        println!(
            "  {:^6} | {:<largura$} | {:>10} | {:>10} | {:>9} | {:>9}",
            modelo.code(),
            nome_modelo(modelo),
            fmt_milhares(total),
            fmt_milhares(achadas),
            fmt_milhares(ausentes),
            cobertura,
        );
    }

    let diretas_faltantes = faltantes.iter().filter(|&c| diretas.contains(c)).count();
    println!(
        "  Faltantes: {} ({} direta(s) da EFD, {} correlacionada(s))",
        fmt_milhares(faltantes.len()),
        fmt_milhares(diretas_faltantes),
        fmt_milhares(faltantes.len() - diretas_faltantes),
    );

    faltantes
}

/// Grava as chaves faltantes em blocos de até 999 por modelo, prontas para pesquisa.
pub fn exportar_chaves_faltantes(chaves: &HashSet<Chave>, base: &Path) -> SpedResult<()> {
    const MAX_LINHAS: usize = 999;

    for (modelo, mut grupo) in agrupar_por_modelo(chaves) {
        grupo.sort_unstable();
        let nome = nome_modelo(&modelo).replace('/', "-");
        for (i, bloco) in grupo.chunks(MAX_LINHAS).enumerate() {
            let caminho = format!("{}-{nome}-{:06}.txt", base.display(), i * MAX_LINHAS);
            let mut writer = BufWriter::new(File::create(&caminho)?);
            for chave in bloco {
                writeln!(writer, "{chave}")?;
            }
            writer.flush()?;
            println!("  Chaves faltantes: <{caminho}>");
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        MapaChaves,
        comum::{
            cabecalho_efd, chave_ficticia_valida, escrever_csv, formatar_chave_efd, linha_efd,
            new_temp_dir,
        },
    };

    fn dv_errado(chave: Chave) -> Chave {
        let s = chave.as_str();
        let ultimo = if s.ends_with('0') { '1' } else { '0' };
        Chave::new(&format!("{}{ultimo}", &s[..43])).unwrap()
    }

    /// A ordem das colunas da EFD é livre: o cabeçalho invertido deve ser aceito.
    #[test]
    fn validar_colunas_efd_aceita_qualquer_ordem() {
        let mut nomes = cabecalho_efd();
        nomes.reverse();
        let headers: csv::StringRecord = nomes.into_iter().collect();
        validar_colunas_efd(&headers, Path::new("efd.csv")).unwrap();
    }

    /// Regressão: TODAS as 42 colunas são essenciais. Remover qualquer uma é erro.
    #[test]
    fn validar_colunas_efd_rejeita_qualquer_coluna_ausente() {
        let nomes = cabecalho_efd();
        assert_eq!(nomes.len(), 42);
        for i in 0..nomes.len() {
            let parcial: csv::StringRecord = nomes
                .iter()
                .enumerate()
                .filter(|&(j, _)| j != i)
                .map(|(_, &nome)| nome)
                .collect();
            assert!(
                matches!(
                    validar_colunas_efd(&parcial, Path::new("efd.csv")),
                    Err(SpedError::MissingEssentialColumn { .. })
                ),
                "ausência da coluna {} deveria ser rejeitada",
                nomes[i]
            );
        }
    }

    #[test]
    fn ler_efd_extrai_chave_formatada_e_expande_correlacionadas() {
        let (dir, _guard) = new_temp_dir("efd_correl");
        let path = dir.join("efd.csv");
        let nfe = chave_ficticia_valida("55", "600547");
        let cte = chave_ficticia_valida("57", "473193");
        let formatada = formatar_chave_efd(nfe.as_str());

        escrever_csv(
            &path,
            b'|',
            csv::QuoteStyle::NonNumeric,
            &cabecalho_efd(),
            &[
                linha_efd(&[("chave_documento", formatada.as_str())]),
                linha_efd(&[("chave_documento", "")]),
            ],
        );

        let grafo = Grafo::new(
            MapaChaves::from([(cte, HashSet::from([nfe]))]),
            &MapaChaves::new(),
        );
        let resumo = ler_efd(&path, &grafo).unwrap();

        assert_eq!(resumo.linhas_lidas, 2);
        assert_eq!(resumo.chaves_diretas, HashSet::from([nfe]));
        assert_eq!(resumo.chaves_totais, HashSet::from([nfe, cte]));
    }

    #[test]
    fn ler_efd_rejeita_cabecalho_sem_coluna_essencial() {
        let (dir, _guard) = new_temp_dir("efd_ruim");
        let path = dir.join("efd_ruim.csv");
        std::fs::write(&path, "ColA|ColB\n1|2\n").unwrap();
        assert!(matches!(
            ler_efd(&path, &Grafo::default()),
            Err(SpedError::MissingEssentialColumn { .. })
        ));
    }

    #[test]
    fn saneamento_remove_apenas_55_e_57_com_dv_invalido() {
        let (dir, _guard) = new_temp_dir("saneamento");
        let nfe_ok = chave_ficticia_valida("55", "1");
        let cte_ok = chave_ficticia_valida("57", "2");
        let nfe_ruim = dv_errado(nfe_ok);
        let cte_ruim = dv_errado(cte_ok);

        let mut chaves = HashSet::from([nfe_ok, cte_ok, nfe_ruim, cte_ruim]);
        sanear_chaves_invalidas(&mut chaves, &dir).unwrap();

        assert_eq!(chaves, HashSet::from([nfe_ok, cte_ok]));
        assert_eq!(
            std::fs::read_to_string(dir.join("chaves_invalidas-nfe.txt"))
                .unwrap()
                .trim(),
            nfe_ruim.as_str()
        );
        assert_eq!(
            std::fs::read_to_string(dir.join("chaves_invalidas-cte.txt"))
                .unwrap()
                .trim(),
            cte_ruim.as_str()
        );
    }

    /// Regressão: modelos fora de 55/57 permanecem no filtro mesmo com DV inválido.
    #[test]
    fn saneamento_preserva_outros_modelos_mesmo_com_dv_invalido() {
        let (dir, _guard) = new_temp_dir("saneamento_outros");
        let cf_e = dv_errado(chave_ficticia_valida("59", "1"));
        let nf3e = dv_errado(chave_ficticia_valida("66", "2"));
        assert!(!cf_e.dv_valido() && !nf3e.dv_valido());

        let mut chaves = HashSet::from([cf_e, nf3e]);
        sanear_chaves_invalidas(&mut chaves, &dir).unwrap();

        assert_eq!(chaves, HashSet::from([cf_e, nf3e]));
        assert!(!dir.join("chaves_invalidas-nfe.txt").exists());
        assert!(!dir.join("chaves_invalidas-cte.txt").exists());
    }

    #[test]
    fn agrupar_por_modelo_ordena_e_chaves_faltantes_e_diferenca() {
        let nfe = chave_ficticia_valida("55", "1");
        let cte = chave_ficticia_valida("57", "2");
        let nf3e = chave_ficticia_valida("66", "3");
        let filtro = HashSet::from([nf3e, cte, nfe]);

        let grupos = agrupar_por_modelo(&filtro);
        assert_eq!(
            grupos.keys().cloned().collect::<Vec<_>>(),
            [ModeloDoc::Nfe55, ModeloDoc::Cte57, ModeloDoc::Nf3e66]
        );
        assert_eq!(grupos[&ModeloDoc::Nfe55], [nfe]);

        let faltantes = chaves_faltantes(&filtro, &HashSet::from([nfe]));
        assert_eq!(faltantes, HashSet::from([cte, nf3e]));
        assert!(chaves_faltantes(&HashSet::new(), &filtro).is_empty());
    }

    /// Regressão (mandamento 08): cada linha exportada são 44 dígitos limpos.
    #[test]
    fn exportacao_separa_por_modelo_ordena_e_usa_blocos_de_999() {
        let (dir, _guard) = new_temp_dir("exportar");
        let base = dir.join("ZZZ-000000-Saida.csv");
        let nfes: Vec<Chave> = (1..=1005)
            .rev()
            .map(|i| chave_ficticia_valida("55", &i.to_string()))
            .collect();
        let cte = chave_ficticia_valida("57", "9");
        let chaves: HashSet<Chave> = nfes.iter().copied().chain([cte]).collect();

        exportar_chaves_faltantes(&chaves, &base).unwrap();

        let arquivo = |modelo: &ModeloDoc, offset: usize| {
            dir.join(format!(
                "{}-{}-{offset:06}.txt",
                base.display(),
                nome_modelo(modelo)
            ))
        };

        let bloco0 = std::fs::read_to_string(arquivo(&ModeloDoc::Nfe55, 0)).unwrap();
        let bloco1 = std::fs::read_to_string(arquivo(&ModeloDoc::Nfe55, 999)).unwrap();
        assert_eq!(bloco0.lines().count(), 999);
        assert_eq!(bloco1.lines().count(), 6);

        let mut esperadas = nfes;
        esperadas.sort_unstable();
        let gravadas: Vec<Chave> = bloco0
            .lines()
            .chain(bloco1.lines())
            .map(|l| Chave::from_raw(l).expect("chave exportada deve ter 44 caracteres limpos"))
            .collect();
        assert_eq!(gravadas, esperadas);

        assert_eq!(
            std::fs::read_to_string(arquivo(&ModeloDoc::Cte57, 0))
                .unwrap()
                .trim(),
            cte.as_str()
        );
    }

    #[test]
    fn efd_resumo_sanear_sincroniza_chaves_diretas_e_totais() {
        let (dir, _guard) = new_temp_dir("sanear_resumo");
        let nfe_ok = chave_ficticia_valida("55", "1");
        let nfe_ruim = dv_errado(chave_ficticia_valida("55", "2"));

        let mut resumo = EfdResumo {
            linhas_lidas: 2,
            chaves_diretas: HashSet::from([nfe_ok, nfe_ruim]),
            chaves_totais: HashSet::from([nfe_ok, nfe_ruim]),
        };
        resumo.sanear(&dir).unwrap();

        assert_eq!(resumo.chaves_diretas, HashSet::from([nfe_ok]));
        assert_eq!(resumo.chaves_totais, HashSet::from([nfe_ok]));
    }

    #[test]
    fn exportacao_vazia_nao_cria_arquivos() {
        let (dir, _guard) = new_temp_dir("exportar_vazio");
        exportar_chaves_faltantes(&HashSet::new(), &dir.join("ZZZ-000000.csv")).unwrap();
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
    }
}
