//! Testes integrados do fluxo completo (EFD -> grafo -> retenção -> enriquecimento).

use std::{collections::HashSet, fs};

use crate::{
    ARQUIVO_CTES, ARQUIVO_NFES, Chave, Correlacoes, Grafo, Opcoes, carregar_correlacoes,
    coletar_resumos,
    comum::{
        cabecalho_doc, cabecalho_efd, chave_ficticia_valida, escrever_csv, formatar_chave_efd,
        indice_doc, linha_doc, linha_efd, mock_config, new_temp_dir,
    },
    enriquecer, exportar_chaves_faltantes, imprimir_cobertura, ler_efd,
    mesclar_arquivos_temporarios, processar_arquivos_csv,
};

#[test]
fn pipeline_completo_efd_docs_e_enriquecimento_com_dados_ficticios() {
    let (dir, _guard) = new_temp_dir("pipeline_completo");

    let nfe_1 = chave_ficticia_valida("55", "1001");
    let nfe_fora = chave_ficticia_valida("55", "9999");
    let cte_1 = chave_ficticia_valida("57", "2001");
    let cte_comp = chave_ficticia_valida("57", "2002");
    let cte_faltante = chave_ficticia_valida("57", "2003");

    let efd_path = dir.join("Info do Contribuinte EFD Contribuicoes.csv");
    escrever_csv(
        &efd_path,
        b'|',
        csv::QuoteStyle::NonNumeric,
        &cabecalho_efd(),
        &[linha_efd(&[(
            "chave_documento",
            formatar_chave_efd(nfe_1.as_str()).as_str(),
        )])],
    );

    escrever_csv(
        &dir.join(ARQUIVO_CTES),
        b';',
        csv::QuoteStyle::Necessary,
        &cabecalho_doc(),
        &[
            linha_doc(&[
                ("chave", cte_1.as_str()),
                ("chave_de_acesso", &format!("{nfe_1}, {cte_comp}")),
                ("valor_item", "200.00"),
                ("remetente_cnpj1", "00.000.000/0001-01"),
            ]),
            linha_doc(&[
                ("chave", cte_comp.as_str()),
                ("chave_de_acesso", &format!("{cte_1}, {cte_faltante}")),
                ("valor_item", "50.00"),
            ]),
        ],
    );

    escrever_csv(
        &dir.join(ARQUIVO_NFES),
        b';',
        csv::QuoteStyle::Necessary,
        &cabecalho_doc(),
        &[
            linha_doc(&[
                ("chave", nfe_1.as_str()),
                ("valor_item", "1000.00"),
                ("ncm", "84713019"),
            ]),
            linha_doc(&[
                ("chave", nfe_fora.as_str()),
                ("valor_item", "500.00"),
                ("ncm", "84713019"),
            ]),
        ],
    );

    let cfg = mock_config(
        &dir,
        efd_path,
        vec![dir.join(ARQUIVO_CTES), dir.join(ARQUIVO_NFES)],
    );

    let Correlacoes { cte_nfes, cte_cte } = carregar_correlacoes(&cfg).unwrap();
    let grafo = Grafo::new(cte_nfes, &cte_cte);

    let mut efd = ler_efd(&cfg.efd_path, &grafo).unwrap();
    efd.sanear(&dir).unwrap();
    assert_eq!(efd.chaves_diretas, HashSet::from([nfe_1]));
    assert_eq!(
        efd.chaves_totais,
        HashSet::from([nfe_1, cte_1, cte_comp, cte_faltante])
    );

    let docs = processar_arquivos_csv(&cfg, &efd.chaves_totais).unwrap();
    assert_eq!(
        docs.chaves_encontradas,
        HashSet::from([nfe_1, cte_1, cte_comp])
    );
    let merge = mesclar_arquivos_temporarios(&cfg).unwrap();
    assert_eq!(merge.registros_dados, 3);

    let faltantes = imprimir_cobertura(
        &efd.chaves_totais,
        &efd.chaves_diretas,
        &docs.chaves_encontradas,
    );
    assert_eq!(faltantes, HashSet::from([cte_faltante]));
    exportar_chaves_faltantes(&faltantes, &cfg.target).unwrap();

    let resumos = coletar_resumos(&cfg.target).unwrap();
    let enr = enriquecer(&cfg.target, &resumos, &Opcoes::default()).unwrap();
    assert_eq!(enr.alteradas, 3);

    let mut rdr = csv::ReaderBuilder::new()
        .delimiter(b';')
        .from_path(&enr.caminho)
        .unwrap();
    let registros: Vec<csv::StringRecord> = rdr.records().map(|r| r.unwrap()).collect();
    assert_eq!(registros.len(), 3);

    let linha_nfe = registros
        .iter()
        .find(|r| Chave::from_raw(r.get(indice_doc("chave")).unwrap()) == Some(nfe_1))
        .unwrap();
    let col2_nfe = linha_nfe.get(indice_doc("chave_de_acesso")).unwrap();
    assert!(col2_nfe.contains("2 CTes:"));
    assert!(col2_nfe.contains("de valor total = 250.00"));
    assert!(
        linha_nfe
            .get(indice_doc("remetente_cnpj1"))
            .unwrap()
            .contains("[Info do CT-e: 00.000.000/0001-01]")
    );

    let linha_cte = registros
        .iter()
        .find(|r| Chave::from_raw(r.get(indice_doc("chave")).unwrap()) == Some(cte_1))
        .unwrap();
    assert_eq!(linha_cte.get(indice_doc("ncm")).unwrap(), "84713019");

    let arq_faltante = dir
        .read_dir()
        .unwrap()
        .filter_map(Result::ok)
        .map(|e| e.path())
        .find(|p| p.extension().is_some_and(|ext| ext == "txt"))
        .unwrap();
    assert_eq!(
        fs::read_to_string(arq_faltante).unwrap().trim(),
        cte_faltante.as_str()
    );
}
