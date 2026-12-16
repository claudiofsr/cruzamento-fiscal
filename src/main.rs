use execution_time::ExecutionTime;
use std::{fs, path::Path, process::ExitCode};

use cruzamento_fiscal::{
    Arguments, Config, Correlacoes, Grafo, SpedResult, carregar_correlacoes, clear_screen,
    coletar_chaves_encontradas, coletar_resumos, enriquecer, exibir_orientacoes_auditoria,
    exportar_chaves_faltantes, fmt_milhares, fmt_tamanho, imprimir_cobertura, imprimir_exemplos,
    imprimir_informacao_segregada, imprimir_versao_do_programa, ler_efd,
    mesclar_arquivos_temporarios, processar_arquivos_csv, sobrescrever_arquivo,
};

fn main() -> ExitCode {
    // 8 MiB por thread worker do Rayon para suportar processamentos profundos sem risco de estouro.
    let _ = rayon::ThreadPoolBuilder::new()
        .stack_size(8 * 1024 * 1024)
        .build_global();

    let args = match Arguments::build() {
        Ok(Some(args)) => args,
        Ok(None) => return ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("\n[ERRO CRÍTICO ao processar argumentos]: {err}\n");
            return ExitCode::FAILURE;
        }
    };

    if let Err(err) = run(&args) {
        eprintln!("\n[ERRO CRÍTICO]: {err}\n");
        return ExitCode::FAILURE;
    }

    ExitCode::SUCCESS
}

fn run(args: &Arguments) -> SpedResult<()> {
    if args.exemplos {
        imprimir_exemplos(env!("CARGO_BIN_NAME"));
        return Ok(());
    }

    let timer = ExecutionTime::start();

    clear_screen(args.clear)?;
    imprimir_versao_do_programa(env!("CARGO_BIN_NAME"));

    if args.exibir_config {
        println!("{args:#?}\n");
    }

    if let Some(efd_path) = &args.efd_path {
        executar_pipeline_completo(efd_path, args)?;
    } else if let Some(doc_path) = &args.doc_path {
        executar_enriquecimento_direto(doc_path, args)?;
    }

    println!();
    timer.print_elapsed_time();

    Ok(())
}

fn executar_pipeline_completo(efd_path: &Path, args: &Arguments) -> SpedResult<()> {
    // [1/5] Arquivos de entrada e grafo de correlações
    println!("[1/5] Arquivos de Entrada e Relacionamentos\n");
    let config = Config::new(efd_path.to_path_buf(), &args.dir, args.verbose)?;
    println!("  CSVs de Documentos Fiscais encontrados:");
    for (i, path) in config.arquivos_csv.iter().enumerate() {
        println!("    [{:02}] {}", i + 1, path.display());
    }
    println!();

    let Correlacoes { cte_nfes, cte_cte } = carregar_correlacoes(&config)?;
    let grafo = Grafo::new(cte_nfes, &cte_cte);

    // [2/5] SPED EFD Contribuições
    println!("\n[2/5] SPED EFD Contribuições\n");
    println!("  Arquivo: {}", config.efd_path.display());

    let mut efd = ler_efd(&config.efd_path, &grafo)?;
    efd.sanear(&args.dir)?;

    let correlacionadas = efd
        .chaves_totais
        .len()
        .saturating_sub(efd.chaves_diretas.len());
    println!(
        "  Linhas lidas: {} | Chaves diretas: {} | Correlacionadas: +{} | Filtro total: {}\n",
        fmt_milhares(efd.linhas_lidas),
        fmt_milhares(efd.chaves_diretas.len()),
        fmt_milhares(correlacionadas),
        fmt_milhares(efd.chaves_totais.len()),
    );
    imprimir_informacao_segregada(&efd.chaves_totais, "EFD Contribuições", args.efd_keys);

    // [3/5] Documentos Fiscais
    println!(
        "[3/5] Documentos Fiscais (Retenção e Consolidação)
"
    );
    exibir_orientacoes_auditoria();

    let (docs, registros_dados) = if args.chaves_ausentes {
        let docs = coletar_chaves_encontradas(&config, &efd.chaves_totais)?;
        println!(
            "  Modo --chaves-ausentes: CSV consolidado não gravado.
"
        );
        (docs, 0)
    } else {
        let docs = processar_arquivos_csv(&config, &efd.chaves_totais)?;
        let merge = mesclar_arquivos_temporarios(&config)?;
        println!(
            "  Consolidado: <{}> | {} registro(s) de dados | {} duplicata(s) removida(s) | {}
",
            config.target.display(),
            fmt_milhares(merge.registros_dados),
            fmt_milhares(merge.duplicatas_removidas),
            fmt_tamanho(merge.tamanho_bytes),
        );
        (docs, merge.registros_dados)
    };
    imprimir_informacao_segregada(
        &docs.chaves_encontradas,
        "Documentos Fiscais",
        args.docs_keys,
    );

    // [4/5] Cruzamento e chaves faltantes
    println!(
        "[4/5] Cruzamento e Chaves Faltantes
"
    );
    let faltantes = imprimir_cobertura(
        &efd.chaves_totais,
        &efd.chaves_diretas,
        &docs.chaves_encontradas,
    );
    if !faltantes.is_empty() {
        exportar_chaves_faltantes(&faltantes, &config.target)?;
    }

    // [5/5] Enriquecimento CT-e / NF-e
    println!(
        "
[5/5] Enriquecimento CT-e / NF-e
"
    );
    if args.chaves_ausentes {
        println!("  Enriquecimento ignorado (--chaves-ausentes).");
        return Ok(());
    }
    if args.sem_enriquecer {
        println!("  Enriquecimento ignorado (--sem-enriquecer).");
        return Ok(());
    }
    if registros_dados == 0 {
        println!("  Nenhum registro retido para enriquecer.");
        return Ok(());
    }

    let resumos = coletar_resumos(&config.target)?;
    let enr = enriquecer(&config.target, &resumos, &args.opcoes_enriquecimento())?;

    if enr.alteradas == 0 {
        fs::remove_file(&enr.caminho)?;
        println!("  Nenhuma correspondência para enriquecer; consolidado mantido sem alterações.");
    } else if args.no_prompt && !args.atualizar_origem {
        println!(
            "  Consolidado enriquecido gravado em: <{}>",
            enr.caminho.display()
        );
    } else {
        fs::rename(&enr.caminho, &config.target)?;
        println!(
            "  Consolidado final enriquecido em: <{}>",
            config.target.display()
        );
    }

    Ok(())
}

fn executar_enriquecimento_direto(doc_path: &Path, args: &Arguments) -> SpedResult<()> {
    println!("[1/2] Coletando resumos e relações\n");
    let resumos = coletar_resumos(doc_path)?;

    if args.verbose {
        println!("\n  Primeiros 10 CT-es resumidos:");
        for (chave, doc) in resumos.ctes.iter().take(10) {
            println!("    {chave}: {doc:?}");
        }
        println!("\n  Primeiras 10 NF-es resumidas:");
        for (chave, doc) in resumos.nfes.iter().take(10) {
            println!("    {chave}: {doc:?}");
        }
        println!();
    }

    println!("[2/2] Gravando arquivo enriquecido\n");
    let enr = enriquecer(doc_path, &resumos, &args.opcoes_enriquecimento())?;

    if enr.alteradas == 0 {
        println!("  Nenhuma correspondência encontrada. Removendo arquivo temporário.");
        fs::remove_file(&enr.caminho)?;
    } else if args.atualizar_origem {
        fs::rename(&enr.caminho, doc_path)?;
        println!("  Arquivo original atualizado automaticamente.");
    } else if args.no_prompt {
        println!(
            "  Arquivo enriquecido gerado em: <{}>",
            enr.caminho.display()
        );
    } else {
        sobrescrever_arquivo(doc_path, &enr.caminho)?;
    }

    Ok(())
}
