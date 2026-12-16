//! Infraestrutura compartilhada: I/O CSV, validacao de cabecalho e formatação.

use std::{
    collections::HashSet,
    fs::{self, File},
    io::{self, BufRead, BufReader, Write},
    path::Path,
    process::Command,
};

use crate::{SpedError, SpedResult};

/// Tipo de arquivo validado, usado nos diagnosticos de cabecalho.
#[derive(Debug, Clone, Copy)]
pub enum TipoDeArquivo {
    EfdContrib,
    DocFiscais,
}

pub(crate) fn abrir_bufreader(path: &Path) -> SpedResult<BufReader<File>> {
    let file = File::open(path).map_err(|e| SpedError::IoReader {
        source: e,
        arquivo: path.to_path_buf(),
    })?;
    Ok(BufReader::new(file))
}

pub(crate) fn build_csv_reader(
    path: &Path,
    delimitador: u8,
) -> SpedResult<csv::Reader<BufReader<File>>> {
    let reader = abrir_bufreader(path)?;
    Ok(csv::ReaderBuilder::new()
        .delimiter(delimitador)
        .has_headers(true)
        .flexible(false)
        .trim(csv::Trim::All)
        .buffer_capacity(128 * 1024)
        .from_reader(reader))
}

/// Rejeita cabecalho vazio, com coluna em branco ou duplicada; devolve os nomes vistos.
pub(crate) fn validar_cabecalho_basico<'a>(
    headers: &'a csv::StringRecord,
    path: &Path,
) -> SpedResult<HashSet<&'a str>> {
    if headers.is_empty() {
        return Err(SpedError::InvalidHeader {
            arquivo: path.to_path_buf(),
            detalhe: "Arquivo CSV vazio ou sem cabecalho.".to_string(),
        });
    }

    let mut vistas = HashSet::with_capacity(headers.len());
    for coluna in headers {
        if coluna.trim().is_empty() {
            return Err(SpedError::InvalidHeader {
                arquivo: path.to_path_buf(),
                detalhe: "Cabecalho contem coluna com nome em branco.".to_string(),
            });
        }
        if !vistas.insert(coluna) {
            return Err(SpedError::InvalidHeader {
                arquivo: path.to_path_buf(),
                detalhe: format!("Cabecalho contem coluna duplicada: '{coluna}'."),
            });
        }
    }

    Ok(vistas)
}

/// Formata inteiros com separador de milhar brasileiro (1.234.567).
pub fn fmt_milhares(n: usize) -> String {
    let s = n.to_string();
    let len = s.len();
    let mut out = String::with_capacity(len + len / 3);
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (len - i).is_multiple_of(3) {
            out.push('.');
        }
        out.push(c);
    }
    out
}

/// Imprime o cabeçalho validado, coluna por coluna, no modo detalhado.
pub(crate) fn imprimir_cabecalho_verbose(
    headers: &csv::StringRecord,
    tipo: TipoDeArquivo,
    arquivo: &Path,
) {
    let mut out = io::stdout().lock();
    let _ = writeln!(out, "\nArquivo validado: <{}>", arquivo.display());
    let _ = writeln!(out, "Tipo: {tipo:?}");
    for (i, nome) in headers.iter().enumerate() {
        let _ = writeln!(out, "  coluna [{:02}]: '{nome}'", i + 1);
    }
    let _ = writeln!(out);
}

/// Formata um tamanho em bytes na unidade binária mais legível.
pub fn fmt_tamanho(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.2} MB", b / MB)
    } else if b >= KB {
        format!("{:.2} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

/// Limpa a tela do terminal quando `--clear` é informado.
pub fn clear_screen(ativar: bool) -> SpedResult<()> {
    if ativar {
        if cfg!(target_os = "windows") {
            Command::new("cmd").args(["/c", "cls"]).status()?;
        } else {
            Command::new("clear").status()?;
        }
    }
    Ok(())
}

/// Exibe identificação do binário a partir dos metadados únicos de Cargo.toml.
pub fn imprimir_versao_do_programa(bin_name: &str) {
    println!(
        "{bin_name} v{} — {}",
        env!("CARGO_PKG_VERSION"),
        env!("CARGO_PKG_DESCRIPTION")
    );
    println!("{}\n", env!("CARGO_PKG_AUTHORS"));
}

/// Exibe exemplos típicos e completos de uso do pipeline unificado.
pub fn imprimir_exemplos(bin_name: &str) {
    imprimir_versao_do_programa(bin_name);
    let texto = format!(
        "EXEMPLOS TÍPICOS E COMPLETOS DE USO

1) Etapa prévia (extração dos XMLs com o read-xml):
   read-xml -catbr --collapse-spaces
   (Gera documentos_fiscais-ctes.csv e documentos_fiscais-nfes.csv no diretório atual)

2) Pipeline completo padrão (filtrar + exportar faltantes + enriquecer consolidado):
   {bin_name} -e \"Info do Contribuinte EFD Contribuicoes.csv\"
   Saídas:
     - ZZZ-<N>-Info da Receita sobre o Contribuinte.csv (já filtrado, sem duplicatas e enriquecido)
     - ZZZ-<N>-...-<Modelo>-000000.txt (chaves faltantes em blocos de até 999 para ReceitaNet-BX)

3) Pipeline completo preservando também o CSV bruto antes do enriquecimento (-n / --no-prompt):
   {bin_name} -ne \"Info do Contribuinte EFD Contribuicoes.csv\"
   Saídas:
     - ZZZ-<N>-Info da Receita sobre o Contribuinte.csv (bruto consolidado)
     - ZZZ-<N>-Info da Receita sobre o Contribuinte.enriquecido.csv (enriquecido)

4) Buscar documentos fiscais em outro diretório (-D) com relatório completo (-c -E -k -v):
   {bin_name} -c -e \"efd/Info do Contribuinte EFD Contribuicoes.csv\" -D \"./csvs_xml\" -E -k -v

5) Apenas filtrar, checar cobertura e exportar faltantes, sem enriquecer (-s / --sem-enriquecer):
   {bin_name} -s -e \"Info do Contribuinte EFD Contribuicoes.csv\"

6) Apenas enriquecer um CSV consolidado já existente (-d):
   a) Modo interativo (pergunta antes de substituir o original):
      {bin_name} -d \"ZZZ-000000-Info da Receita sobre o Contribuinte.csv\"
   b) Atualiza o original automaticamente (-a):
      {bin_name} -a -d \"ZZZ-000000-Info da Receita sobre o Contribuinte.csv\"
   c) Gera apenas *.enriquecido.csv sem perguntar (-n):
      {bin_name} -n -d \"ZZZ-000000-Info da Receita sobre o Contribuinte.csv\"

7) Ajustar limites de enriquecimento (-m max-char, -i max-info, -t max-item):
   {bin_name} -e \"Info do Contribuinte EFD Contribuicoes.csv\" -m 5000 -i 15 -t 5
     -m 5000 : até 5.000 caracteres por coluna ao anexar metadados
     -i 15   : até 15 CT-es/NF-es relacionados em [Info do CT-e: ...] / [Info da NF-e: ...]
     -t 5    : Top 5 NCMs por valor em [Top NCMs: ...] na coluna Descrição NCM

8) Exemplo do resultado enriquecido nas colunas-chave:
   - Em NF-e (Inf. NFe - Chave de acesso da NF-e):
       NFe: <chave_44d>, 2 CTes: [<cte_maior>, <cte_menor>] de valor total = 1250.00
   - Em CT-e (Código NCM : NF Item (Todos)):
       84713019   (NCM do item válido de maior valor entre todas as NF-es ligadas ao CT-e)
   - Em CT-e (Descrição NCM : NF Item (Todos)):
       [Top NCMs: 84713019 = R$ 68000.00 (68.00%); 84145110 = R$ 22000.00 (22.00%); 39269090 = R$ 10000.00 (10.00%)]
"
    );
    println!("{texto}");
}

/// Pergunta ao usuário se deseja substituir `original` por `alterado`.
pub fn sobrescrever_arquivo(original: &Path, alterado: &Path) -> SpedResult<()> {
    decidir_sobrescrita(original, alterado, &mut io::stdin().lock())
}

/// Núcleo da decisão de sobrescrita, testável com qualquer `BufRead`.
///
/// EOF (stdin fechado, pipe ou execução sem terminal) equivale a "não": o original
/// é preservado e o `*.enriquecido.csv` permanece em disco.
fn decidir_sobrescrita(
    original: &Path,
    alterado: &Path,
    entrada: &mut impl BufRead,
) -> SpedResult<()> {
    if !original.exists() || !alterado.exists() {
        return Ok(());
    }
    println!(
        "Arquivo Original: '{}'\nArquivo Alterado: '{}'",
        original.display(),
        alterado.display()
    );
    loop {
        println!("\nSobrescrever o Arquivo Original pelo Arquivo Alterado?");
        print!("Digite s ou n (sim ou não): ");
        io::stdout().flush()?;
        let mut resposta = String::new();
        if entrada.read_line(&mut resposta)? == 0 {
            println!("\nSem resposta (EOF): arquivo original preservado.");
            break;
        }
        match resposta.trim().to_lowercase().as_str() {
            "s" | "y" | "sim" => {
                fs::rename(alterado, original)?;
                println!("Arquivo original atualizado.");
                break;
            }
            "n" | "nao" | "não" => break,
            _ => {}
        }
    }
    println!();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::comum::new_temp_dir;
    use std::io::Cursor;

    #[test]
    fn fmt_milhares_separa_de_tres_em_tres() {
        assert_eq!(fmt_milhares(0), "0");
        assert_eq!(fmt_milhares(999), "999");
        assert_eq!(fmt_milhares(1000), "1.000");
        assert_eq!(fmt_milhares(1_234_567), "1.234.567");
    }

    #[test]
    fn cabecalho_basico_rejeita_vazio_branco_e_duplicado() {
        let path = Path::new("ficticio.csv");
        assert!(validar_cabecalho_basico(&csv::StringRecord::new(), path).is_err());

        let branco: csv::StringRecord = ["a", "  "].into_iter().collect();
        assert!(validar_cabecalho_basico(&branco, path).is_err());

        let duplicado: csv::StringRecord = ["a", "a"].into_iter().collect();
        assert!(validar_cabecalho_basico(&duplicado, path).is_err());

        let ok: csv::StringRecord = ["a", "b"].into_iter().collect();
        assert_eq!(validar_cabecalho_basico(&ok, path).unwrap().len(), 2);
    }

    #[test]
    fn fmt_tamanho_usa_unidade_binaria() {
        assert_eq!(fmt_tamanho(512), "512 B");
        assert_eq!(fmt_tamanho(1536), "1.50 KB");
        assert_eq!(fmt_tamanho(2 * 1024 * 1024), "2.00 MB");
    }

    /// Regressão (B1): EOF encerra a decisão em vez de girar para sempre.
    #[test]
    fn eof_preserva_original_sem_loop_infinito() {
        let (dir, _g) = new_temp_dir("sobrescrita_eof");
        let original = dir.join("original.csv");
        let alterado = dir.join("alterado.csv");
        fs::write(&original, "bruto").unwrap();
        fs::write(&alterado, "enriquecido").unwrap();
        decidir_sobrescrita(&original, &alterado, &mut Cursor::new("")).unwrap();
        assert_eq!(fs::read_to_string(&original).unwrap(), "bruto");
        assert!(alterado.exists(), "sem resposta, o enriquecido é mantido");
        // EOF após resposta inválida também encerra.
        decidir_sobrescrita(&original, &alterado, &mut Cursor::new("talvez\n")).unwrap();
        assert_eq!(fs::read_to_string(&original).unwrap(), "bruto");
    }

    /// Resposta inválida repete o prompt; "n" preserva e "s" substitui.
    #[test]
    fn respostas_invalida_nao_e_sim_controlam_a_sobrescrita() {
        let (dir, _g) = new_temp_dir("sobrescrita_respostas");
        let original = dir.join("original.csv");
        let alterado = dir.join("alterado.csv");
        fs::write(&original, "bruto").unwrap();
        fs::write(&alterado, "enriquecido").unwrap();
        decidir_sobrescrita(&original, &alterado, &mut Cursor::new("x\nn\n")).unwrap();
        assert_eq!(fs::read_to_string(&original).unwrap(), "bruto");
        assert!(alterado.exists());
        decidir_sobrescrita(&original, &alterado, &mut Cursor::new("s\n")).unwrap();
        assert_eq!(fs::read_to_string(&original).unwrap(), "enriquecido");
        assert!(!alterado.exists());
    }
}
