use crate::{SpedError, SpedResult};
use std::path::{Path, PathBuf};

/// CSV de CT-es gerado por `read-xml -catbr --collapse-spaces`.
pub const ARQUIVO_CTES: &str = "documentos_fiscais-ctes.csv";

/// CSV de NF-es gerado por `read-xml -catbr --collapse-spaces`.
pub const ARQUIVO_NFES: &str = "documentos_fiscais-nfes.csv";

/// Caminhos e opções de uma execução do cruzamento.
#[derive(Debug)]
pub struct Config {
    pub efd_path: PathBuf,
    pub arquivos_csv: Vec<PathBuf>,
    pub target: PathBuf,
    pub verbose: bool,
}

impl Config {
    /// Descobre os CSVs em `dir` e reserva um nome de consolidado ainda inexistente.
    pub fn new(efd_path: PathBuf, dir: &Path, verbose: bool) -> SpedResult<Self> {
        Ok(Self {
            efd_path,
            arquivos_csv: search_csv_files(dir)?,
            target: novo_target(dir),
            verbose,
        })
    }

    /// CSV de CT-es entre os arquivos encontrados, se existir.
    pub fn arquivo_ctes(&self) -> Option<&Path> {
        self.arquivos_csv
            .iter()
            .map(PathBuf::as_path)
            .find(|path| path.file_name().is_some_and(|nome| nome == ARQUIVO_CTES))
    }

    /// Caminho temporário determinístico por arquivo de entrada.
    pub fn temp_path(&self, path: &Path) -> PathBuf {
        let hash = blake3::hash(path.display().to_string().as_bytes());
        let hex = hash.to_hex();
        PathBuf::from(format!("{}.tmp.{}", self.target.display(), &hex[..16]))
    }
}

/// Sufixo de 6 dígitos derivado do relógio: evita colidir com execuções anteriores
/// sem depender de gerador aleatório. `create_new` garante a não sobrescrita.
fn novo_target(dir: &Path) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    dir.join(format!(
        "ZZZ-{:06}-Info da Receita sobre o Contribuinte.csv",
        nanos % 1_000_000
    ))
}

/// Localiza os CSVs de Documentos Fiscais gerados pelo `read-xml`, CT-es antes de NF-es.
pub fn search_csv_files(dir: &Path) -> SpedResult<Vec<PathBuf>> {
    let arquivos: Vec<PathBuf> = [ARQUIVO_CTES, ARQUIVO_NFES]
        .iter()
        .map(|nome| dir.join(nome))
        .filter(|path| path.is_file())
        .collect();

    if arquivos.is_empty() {
        return Err(SpedError::NoCSVFilesFound);
    }
    Ok(arquivos)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::comum::new_temp_dir;
    use std::fs::File;

    #[test]
    fn search_csv_files_filtra_e_ordena() {
        let (dir, _guard) = new_temp_dir("busca_csv");
        assert!(matches!(
            search_csv_files(&dir),
            Err(SpedError::NoCSVFilesFound)
        ));

        for nome in [
            ARQUIVO_NFES,
            ARQUIVO_CTES,
            "2024-CTe-Destinatario.csv",
            "ignorar.txt",
        ] {
            File::create(dir.join(nome)).unwrap();
        }

        let nomes: Vec<String> = search_csv_files(&dir)
            .unwrap()
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(nomes, [ARQUIVO_CTES, ARQUIVO_NFES]);
    }

    #[test]
    fn temp_path_deterministico_e_distinto() {
        let cfg = Config {
            efd_path: PathBuf::from("efd.csv"),
            arquivos_csv: vec![],
            target: PathBuf::from("/tmp/saida.csv"),
            verbose: false,
        };
        let a1 = cfg.temp_path(Path::new("a.csv"));
        let a2 = cfg.temp_path(Path::new("a.csv"));
        let b = cfg.temp_path(Path::new("b.csv"));
        assert!(a1.to_string_lossy().starts_with("/tmp/saida.csv.tmp."));
        assert_eq!(a1, a2);
        assert_ne!(a1, b);
    }

    #[test]
    fn mensagem_csv_ausente_cita_os_nomes_esperados() {
        let msg = SpedError::NoCSVFilesFound.to_string();
        assert!(msg.contains(ARQUIVO_CTES));
        assert!(msg.contains(ARQUIVO_NFES));
    }

    #[test]
    fn search_csv_files_ignora_diretorio_com_nome_de_csv() {
        let (dir, _guard) = new_temp_dir("busca_csv_dir");
        std::fs::create_dir(dir.join(ARQUIVO_CTES)).unwrap();
        assert!(matches!(
            search_csv_files(&dir),
            Err(SpedError::NoCSVFilesFound)
        ));
    }
}
