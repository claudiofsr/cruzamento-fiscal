//! Três cenários complexos e testes de regressão (dados 100% fictícios).

use std::{collections::HashSet, fs};

use crate::{
    ARQUIVO_CTES, ARQUIVO_NFES, Chave, Correlacoes, Grafo, MapaChaves, ModeloDoc, Opcoes,
    calcular_dv, carregar_correlacoes, coletar_resumos,
    comum::{
        cabecalho_doc, cabecalho_efd, chave_ficticia_valida, escrever_csv, formatar_chave_efd,
        indice_doc, linha_doc, linha_efd, mock_config, new_temp_dir,
    },
    enriquecer, exportar_chaves_faltantes, imprimir_cobertura, ler_efd,
    mesclar_arquivos_temporarios, processar_arquivos_csv,
};

fn chave_alfanumerica_valida(modelo: &str, cnpj_14: &str, n: u32) -> Chave {
    let corpo = format!("352607{cnpj_14}{modelo}{n:021}");
    let dv = calcular_dv(&corpo).unwrap();
    Chave::new(&format!("{corpo}{dv}")).unwrap()
}

fn chave_com_dv_errado(chave: Chave) -> Chave {
    let s = chave.as_str();
    let ultimo = if s.ends_with('0') { '1' } else { '0' };
    Chave::new(&format!("{}{ultimo}", &s[..43])).unwrap()
}

/// Cenário 1: Carga fracionada + cadeia longa (CT-e 1 <-> CT-e 2 <-> CT-e 3) +
/// segundo transportador independente + isolamento estrito de NF-es irmãs.
///
/// Evita regressões de:
/// - vazamento transitivo para NF-es irmãs ou outro transportador (CT-e 4);
/// - contagem indevida de NF-e retida pela coluna 2 como "encontrada";
/// - duplicação de linhas entre CSVs diferentes no merge BLAKE3;
/// - soma errada de frete quando há outra componente no mesmo CSV.
#[test]
fn cenario_1_carga_fracionada_cadeia_longa_e_isolamento_de_nfes_irmas() {
    let (dir, _guard) = new_temp_dir("cenario_1");

    let nfe_a = chave_ficticia_valida("55", "101"); // na EFD
    let nfe_b = chave_ficticia_valida("55", "102"); // carga fracionada no CT-e 1 e no CT-e 4 (fora da EFD)
    let nfe_c = chave_ficticia_valida("55", "103"); // no CT-e 3, mas fora da EFD
    let nfe_d = chave_ficticia_valida("55", "104"); // somente no CT-e 4 (outro frete)
    let nfe_e = chave_ficticia_valida("55", "105"); // componente independente

    let cte_1 = chave_ficticia_valida("57", "201");
    let cte_2 = chave_ficticia_valida("57", "202"); // complementar de cte_1
    let cte_3 = chave_ficticia_valida("57", "203"); // substituto de cte_2
    let cte_4 = chave_ficticia_valida("57", "204"); // outro transportador que levou nfe_b
    let cte_10 = chave_ficticia_valida("57", "210"); // outra componente
    let cte_11 = chave_ficticia_valida("57", "211");

    let efd_path = dir.join("efd.csv");
    escrever_csv(
        &efd_path,
        b'|',
        csv::QuoteStyle::NonNumeric,
        &cabecalho_efd(),
        &[linha_efd(&[(
            "chave_documento",
            formatar_chave_efd(nfe_a.as_str()).as_str(),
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
                ("chave_de_acesso", &format!("{nfe_a}, {nfe_b}, {cte_2}")),
                ("valor_item", "300.00"),
                ("inicio_municipio", "CAMPINAS"),
            ]),
            linha_doc(&[
                ("chave", cte_2.as_str()),
                ("chave_de_acesso", &format!("{cte_1}, {cte_3}")),
                ("valor_item", "100.00"),
                ("inicio_municipio", "JUNDIAI"),
            ]),
            linha_doc(&[
                ("chave", cte_3.as_str()),
                ("chave_de_acesso", &format!("{cte_2}, {nfe_c}")),
                ("valor_item", "50.00"),
                ("inicio_municipio", "LIMEIRA"),
            ]),
            linha_doc(&[
                ("chave", cte_4.as_str()),
                ("chave_de_acesso", &format!("{nfe_b}, {nfe_d}")),
                ("valor_item", "900.00"),
            ]),
            linha_doc(&[
                ("chave", cte_10.as_str()),
                ("chave_de_acesso", &format!("{cte_11}, {nfe_e}")),
                ("valor_item", "700.00"),
            ]),
        ],
    );

    // nfe_b cita cte_1 na coluna 2; cte_1 duplicada propositalmente aqui não deve duplicar no merge.
    let linha_cte_1_dup = linha_doc(&[
        ("chave", cte_1.as_str()),
        ("chave_de_acesso", &format!("{nfe_a}, {nfe_b}, {cte_2}")),
        ("valor_item", "300.00"),
        ("inicio_municipio", "CAMPINAS"),
    ]);
    escrever_csv(
        &dir.join(ARQUIVO_NFES),
        b';',
        csv::QuoteStyle::Necessary,
        &cabecalho_doc(),
        &[
            linha_doc(&[
                ("chave", nfe_a.as_str()),
                ("valor_item", "1500.00"),
                ("ncm", "84713019"),
            ]),
            linha_doc(&[
                ("chave", nfe_b.as_str()),
                ("chave_de_acesso", cte_1.as_str()),
                ("valor_item", "800.00"),
            ]),
            linha_doc(&[("chave", nfe_d.as_str()), ("valor_item", "400.00")]),
            linha_cte_1_dup,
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

    // Regressão: somente NF-e A e a cadeia {CT-e 1, 2, 3} entram no filtro.
    // NF-e B, NF-e C, CT-e 4 e componente {10, 11} NÃO podem vazar.
    assert_eq!(efd.chaves_diretas, HashSet::from([nfe_a]));
    assert_eq!(
        efd.chaves_totais,
        HashSet::from([nfe_a, cte_1, cte_2, cte_3])
    );

    let docs = processar_arquivos_csv(&cfg, &efd.chaves_totais).unwrap();
    // NF-e B é retida pela coluna 2 (cita CT-e 1), mas NÃO conta como encontrada.
    assert_eq!(
        docs.chaves_encontradas,
        HashSet::from([nfe_a, cte_1, cte_2, cte_3])
    );

    let merge = mesclar_arquivos_temporarios(&cfg).unwrap();
    // 5 linhas retidas (cte_1, cte_2, cte_3, nfe_a, nfe_b) + 1 duplicata exata removida.
    assert_eq!(merge.registros_dados, 5);
    assert_eq!(merge.duplicatas_removidas, 1);

    let faltantes = imprimir_cobertura(
        &efd.chaves_totais,
        &efd.chaves_diretas,
        &docs.chaves_encontradas,
    );
    assert!(faltantes.is_empty());

    let resumos = coletar_resumos(&cfg.target).unwrap();
    let enr = enriquecer(&cfg.target, &resumos, &Opcoes::default()).unwrap();

    let mut rdr = csv::ReaderBuilder::new()
        .delimiter(b';')
        .from_path(&enr.caminho)
        .unwrap();
    let registros: Vec<csv::StringRecord> = rdr.records().map(|r| r.unwrap()).collect();

    let row_nfe_a = registros
        .iter()
        .find(|r| Chave::from_raw(r.get(indice_doc("chave")).unwrap()) == Some(nfe_a))
        .unwrap();
    let resumo_nfe_a = row_nfe_a.get(indice_doc("chave_de_acesso")).unwrap();
    assert!(resumo_nfe_a.contains("3 CTes:"));
    assert!(resumo_nfe_a.contains("de valor total = 450.00"));
    assert!(!resumo_nfe_a.contains(cte_4.as_str()));
}

/// Cenário 2: Separação estrita por ModeloDoc no DSU (57 vs 67), CNPJ alfanumérico
/// (NT 2026.004) em minúsculas na EFD e saneamento seletivo de DV (somente 55 e 57).
#[test]
fn cenario_2_separacao_modelos_dsu_cnpj_alfanumerico_e_saneamento_seletivo() {
    let (dir, _guard) = new_temp_dir("cenario_2");

    let nfe_alnum = chave_alfanumerica_valida("55", "12ABC345000190", 501);
    let nfe_bad = chave_com_dv_errado(chave_ficticia_valida("55", "502"));
    let cte_bad = chave_com_dv_errado(chave_ficticia_valida("57", "503"));
    let nfce_bad = chave_com_dv_errado(chave_ficticia_valida("65", "504"));
    let nf3e_bad = chave_com_dv_errado(chave_ficticia_valida("66", "505"));

    let cte_57_a = chave_alfanumerica_valida("57", "12ABC345000190", 601);
    let cte_57_b = chave_ficticia_valida("57", "602");
    let cte_os_67_a = chave_ficticia_valida("67", "701");
    let cte_os_67_b = chave_ficticia_valida("67", "702");

    // Grafo com vínculo entre modelos diferentes (57 <-> 67).
    let cte_nfes = MapaChaves::from([(cte_57_a, HashSet::from([nfe_alnum]))]);
    let cte_cte = MapaChaves::from([
        (cte_57_a, HashSet::from([cte_57_b])),
        (cte_57_b, HashSet::from([cte_os_67_a])),
        (cte_os_67_a, HashSet::from([cte_os_67_b])),
    ]);
    let grafo = Grafo::new(cte_nfes, &cte_cte);

    // Regressão Mandamento 12: componentes DSU não cruzam 57 com 67, e 67 não herda nfe_alnum.
    assert_eq!(
        grafo.componentes.related_ctes(cte_57_a),
        &[cte_57_b, cte_57_a]
    );
    assert_eq!(
        grafo.componentes.related_ctes(cte_os_67_a),
        &[cte_os_67_a, cte_os_67_b]
    );
    assert!(grafo.cte_nfes[&cte_57_b].contains(&nfe_alnum));
    assert!(!grafo.cte_nfes.contains_key(&cte_os_67_a));

    let efd_path = dir.join("efd.csv");
    let nfe_alnum_min = formatar_chave_efd(&nfe_alnum.as_str().to_ascii_lowercase());
    escrever_csv(
        &efd_path,
        b'|',
        csv::QuoteStyle::NonNumeric,
        &cabecalho_efd(),
        &[
            linha_efd(&[("chave_documento", &nfe_alnum_min)]),
            linha_efd(&[("chave_documento", nfe_bad.as_str())]),
            linha_efd(&[("chave_documento", cte_bad.as_str())]),
            linha_efd(&[("chave_documento", nfce_bad.as_str())]),
            linha_efd(&[("chave_documento", nf3e_bad.as_str())]),
        ],
    );

    let mut efd = ler_efd(&efd_path, &grafo).unwrap();
    efd.sanear(&dir).unwrap();

    // 55 e 57 com DV inválido são saneados; 65 e 66 permanecem mesmo com DV inválido.
    assert_eq!(
        efd.chaves_diretas,
        HashSet::from([nfe_alnum, nfce_bad, nf3e_bad])
    );
    assert_eq!(
        efd.chaves_totais,
        HashSet::from([nfe_alnum, cte_57_a, cte_57_b, nfce_bad, nf3e_bad])
    );
    assert_eq!(
        nfe_alnum.emitente_cnpj().unwrap().formatado(),
        "12.ABC.345/0001-90"
    );

    assert_eq!(
        fs::read_to_string(dir.join("chaves_invalidas-nfe.txt"))
            .unwrap()
            .trim(),
        nfe_bad.as_str()
    );
    assert_eq!(
        fs::read_to_string(dir.join("chaves_invalidas-cte.txt"))
            .unwrap()
            .trim(),
        cte_bad.as_str()
    );

    let faltantes = imprimir_cobertura(&efd.chaves_totais, &efd.chaves_diretas, &HashSet::new());
    let base_out = dir.join("ZZZ-000000-Saida.csv");
    exportar_chaves_faltantes(&faltantes, &base_out).unwrap();

    // Exportação separada por ModeloDoc e sem apóstrofos/aspas.
    let txt_55 = format!(
        "{}-{}-000000.txt",
        base_out.display(),
        ModeloDoc::Nfe55.descricao()
    );
    let txt_57 = format!(
        "{}-{}-000000.txt",
        base_out.display(),
        ModeloDoc::Cte57.descricao()
    );
    let txt_65 = format!(
        "{}-{}-000000.txt",
        base_out.display(),
        ModeloDoc::Nfce65.descricao()
    );
    assert_eq!(
        fs::read_to_string(txt_55).unwrap().trim(),
        nfe_alnum.as_str()
    );
    assert_eq!(
        fs::read_to_string(txt_57)
            .unwrap()
            .lines()
            .collect::<Vec<_>>(),
        vec![cte_57_b.as_str(), cte_57_a.as_str()]
    );
    assert_eq!(
        fs::read_to_string(txt_65).unwrap().trim(),
        nfce_bad.as_str()
    );
}

/// Cenário 3: Regras estritas de enriquecimento (Mandamentos 02, 03 e 04):
/// canceladas, itens < DELTA, NCM ausente vs zerado vs preenchido, max_info,
/// max_char e remoção de apóstrofos legados sem inventar dados.
#[test]
fn cenario_3_enriquecimento_canceladas_delta_ncm_limites_e_chaves_limpas() {
    let (dir, _guard) = new_temp_dir("cenario_3");
    let path = dir.join("consolidado.csv");

    let nfe = chave_ficticia_valida("55", "801");
    let cte_a = chave_ficticia_valida("57", "811");
    let cte_b = chave_ficticia_valida("57", "812");
    let cte_c = chave_ficticia_valida("57", "813");
    let cte_d = chave_ficticia_valida("57", "814");
    let cte_canc = chave_ficticia_valida("57", "815");

    let obs_gigante = "X".repeat(120);

    escrever_csv(
        &path,
        b';',
        csv::QuoteStyle::Necessary,
        &cabecalho_doc(),
        &[
            // NF-e multi-item: item menor sem NCM, item principal com NCM válido, item cancelado e item < DELTA.
            linha_doc(&[
                ("chave", nfe.as_str()),
                ("valor_item", "120.00"),
                ("ncm", ""),
                ("descricao_mercadoria", "ITEM SECUNDARIO"),
            ]),
            linha_doc(&[
                ("chave", &format!("'{nfe}'")),
                ("valor_item", "850.00"),
                ("ncm", "84713019"),
                ("descricao_mercadoria", "ITEM PRINCIPAL"),
            ]),
            linha_doc(&[
                ("chave", nfe.as_str()),
                ("cancelada", "Sim"),
                ("valor_item", "9999.00"),
                ("descricao_mercadoria", "CANCELADA NAO DEVE VENCER"),
            ]),
            linha_doc(&[
                ("chave", nfe.as_str()),
                ("valor_item", "0.00001"),
                ("descricao_mercadoria", "ABAIXO DE DELTA"),
            ]),
            // 4 CT-es ativos em ordem decrescente de valor + 1 CT-e cancelado.
            linha_doc(&[
                ("chave", cte_a.as_str()),
                ("chave_de_acesso", nfe.as_str()),
                ("valor_item", "400.00"),
                ("ncm", ""),
                ("inicio_municipio", "CAMPINAS"),
                ("observacoes_gerais", &obs_gigante),
            ]),
            linha_doc(&[
                ("chave", cte_b.as_str()),
                ("chave_de_acesso", nfe.as_str()),
                ("valor_item", "300.00"),
                ("ncm", "00000000"),
                ("inicio_municipio", "SOROCABA"),
            ]),
            linha_doc(&[
                ("chave", cte_c.as_str()),
                ("chave_de_acesso", nfe.as_str()),
                ("valor_item", "200.00"),
                ("ncm", "84145110"),
                ("inicio_municipio", "CURITIBA"),
            ]),
            linha_doc(&[
                ("chave", cte_d.as_str()),
                ("chave_de_acesso", nfe.as_str()),
                ("valor_item", "100.00"),
                ("ncm", ""),
                ("inicio_municipio", "LONDRINA"),
            ]),
            linha_doc(&[
                ("chave", cte_canc.as_str()),
                ("chave_de_acesso", nfe.as_str()),
                ("cancelada", "SIM"),
                ("valor_item", "5000.00"),
                ("inicio_municipio", "IGNORAR CANCELADO"),
            ]),
        ],
    );

    let resumos = coletar_resumos(&path).unwrap();
    let s_nfe = &resumos.nfes[&nfe];
    assert_eq!(s_nfe.num_de_itens, 2);
    assert!((s_nfe.item_valor_total - 970.00).abs() < 1e-6);
    assert!((s_nfe.item_valor_maximo - 850.00).abs() < 1e-6);
    assert_eq!(s_nfe.ncm, "84713019");

    let opcoes = Opcoes {
        max_char: 120,
        max_info: 2,
        ..Opcoes::default()
    };
    let out = enriquecer(&path, &resumos, &opcoes).unwrap();

    let mut rdr = csv::ReaderBuilder::new()
        .delimiter(b';')
        .from_path(&out.caminho)
        .unwrap();
    let registros: Vec<csv::StringRecord> = rdr.records().map(|r| r.unwrap()).collect();

    // Linha 1 (NF-e ativa): resumo com 4 CT-es ativos (= 1000.00), sem o cancelado.
    let col2_nfe = registros[0].get(indice_doc("chave_de_acesso")).unwrap();
    assert!(col2_nfe.contains("4 CTes:"));
    assert!(col2_nfe.contains("de valor total = 1000.00"));
    assert!(!col2_nfe.contains(cte_canc.as_str()));

    // max_info=2 -> injeta CAMPINAS e SOROCABA, exclui CURITIBA e LONDRINA.
    let mun_nfe = registros[0].get(indice_doc("inicio_municipio")).unwrap();
    assert!(mun_nfe.contains("CAMPINAS"));
    assert!(mun_nfe.contains("SOROCABA"));
    assert!(!mun_nfe.contains("CURITIBA"));
    assert!(!mun_nfe.contains("LONDRINA"));
    assert!(!mun_nfe.contains("IGNORAR CANCELADO"));

    // max_char=120 -> observacoes_gerais com 120 chars não pode ultrapassar o limite.
    assert!(
        registros[0]
            .get(indice_doc("observacoes_gerais"))
            .unwrap()
            .is_empty()
    );

    // Regressão Mandamento 04: linha 2 tinha apóstrofos na chave; saída sai limpa.
    assert_eq!(registros[1].get(indice_doc("chave")).unwrap(), nfe.as_str());

    // NCM do CT-e é sobrescrito incondicionalmente pelo item válido de maior valor das NF-es (84713019).
    assert_eq!(registros[4].get(indice_doc("ncm")).unwrap(), "84713019");
    assert_eq!(registros[5].get(indice_doc("ncm")).unwrap(), "84713019");
    assert_eq!(registros[6].get(indice_doc("ncm")).unwrap(), "84713019");

    // Metadado da NF-e no CT-e vem do item ativo de maior valor (ITEM PRINCIPAL), nunca do cancelado.
    let desc_cte_a = registros[4]
        .get(indice_doc("descricao_mercadoria"))
        .unwrap();
    assert!(desc_cte_a.contains("ITEM PRINCIPAL"));
    assert!(!desc_cte_a.contains("CANCELADA"));

    let texto_completo = fs::read_to_string(&out.caminho).unwrap();
    assert!(!texto_completo.contains("<N/D>"));
    assert!(!texto_completo.contains(&format!("'{nfe}'")));
}
