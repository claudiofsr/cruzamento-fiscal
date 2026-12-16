use crate::Opcoes;
use clap::{
    Parser,
    builder::{
        Styles,
        styling::{AnsiColor, Effects},
    },
};
use std::path::PathBuf;

/// Custom Clap styling to mimic a beautiful colored help menu.
fn get_styles() -> Styles {
    let cyan = AnsiColor::Cyan.on_default();
    let green = AnsiColor::Green.on_default();
    let yellow = AnsiColor::Yellow.on_default();

    Styles::styled()
        .header(yellow | Effects::BOLD)
        .usage(yellow | Effects::BOLD)
        .literal(green)
        .placeholder(cyan)
}

// https://docs.rs/clap/latest/clap/struct.Command.html#method.help_template
const APPLET_TEMPLATE: &str = "\
{before-help}
{about-with-newline}
{usage-heading} {usage}

{all-args}
{after-help}";

#[derive(Parser, Debug)]
#[command(
    // Read from `Cargo.toml`
    author, version, about,
    long_about = None,
    next_line_help = true,
    help_template = APPLET_TEMPLATE,
    styles=get_styles(),
)]
pub struct Arguments {
    /// CSV da EFD Contribuições (pipeline completo: filtrar, cruzar e enriquecer)
    #[arg(short = 'e', long, required_unless_present_any = ["doc_path", "exemplos"], conflicts_with = "doc_path")]
    pub efd_path: Option<PathBuf>,

    /// CSV consolidado de Documentos Fiscais (executa somente enriquecimento CT-e / NF-e)
    #[arg(short = 'd', long, required_unless_present_any = ["efd_path", "exemplos"], conflicts_with = "efd_path")]
    pub doc_path: Option<PathBuf>,

    /// Diretório dos CSVs de Documentos Fiscais (padrão: diretório atual)
    #[arg(short = 'D', long, default_value = ".")]
    pub dir: PathBuf,

    /// No fluxo com -e, executa apenas filtragem e cruzamento sem enriquecer o consolidado
    #[arg(short = 's', long, default_value_t = false)]
    pub sem_enriquecer: bool,

    /// Apenas apura cobertura e exporta chaves ausentes (.txt até 999 por arquivo), sem gravar CSV nem enriquecer
    #[arg(short = 'A', long, requires = "efd_path", conflicts_with = "doc_path")]
    pub chaves_ausentes: bool,

    /// Atualizar o arquivo CSV de origem automaticamente após enriquecer
    #[arg(short = 'a', long, default_value_t = false)]
    pub atualizar_origem: bool,

    /// Não perguntar se deseja sobrescrever (mantém *.enriquecido.csv)
    #[arg(short = 'n', long, default_value_t = false)]
    pub no_prompt: bool,

    /// Limite máximo de caracteres por coluna ao anexar metadados
    #[arg(short = 'm', long, default_value_t = 3000)]
    pub max_char: usize,

    /// Quantidade máxima de CT-es/NF-es anexados por linha
    #[arg(short = 'i', long, default_value_t = 10)]
    pub max_info: usize,

    /// Quantidade máxima de itens/NCMs no resumo [Top NCMs] da coluna Descrição NCM
    #[arg(short = 't', long, default_value_t = 10)]
    pub max_item: usize,

    /// Limpar a tela antes de iniciar
    #[arg(short = 'c', long, default_value_t = false)]
    pub clear: bool,

    /// Imprimir chaves contidas na EFD Contribuições, ordenadas
    #[arg(short = 'E', long, default_value_t = false)]
    pub efd_keys: bool,

    /// Imprimir chaves encontradas nos Documentos Fiscais, ordenadas
    #[arg(short = 'k', long, default_value_t = false)]
    pub docs_keys: bool,

    /// Exibir configuração carregada
    #[arg(short = 'x', long, default_value_t = false)]
    pub exibir_config: bool,

    /// Exibir exemplos típicos e completos de uso
    #[arg(short = 'X', long, conflicts_with_all = ["efd_path", "doc_path"])]
    pub exemplos: bool,

    /// Ativar modo detalhado (verbose)
    #[arg(short = 'v', long, default_value_t = false)]
    pub verbose: bool,
}

impl Arguments {
    /// Processa os argumentos da CLI seguindo o padrão de saída limpa para --help/--version.
    pub fn build() -> Result<Option<Self>, clap::Error> {
        match Self::try_parse() {
            Ok(args) => Ok(Some(args)),
            Err(err)
                if matches!(
                    err.kind(),
                    clap::error::ErrorKind::DisplayHelp | clap::error::ErrorKind::DisplayVersion
                ) =>
            {
                let _ = err.print();
                Ok(None)
            }
            Err(err) => Err(err),
        }
    }

    pub fn opcoes_enriquecimento(&self) -> Opcoes {
        Opcoes {
            max_char: self.max_char,
            max_info: self.max_info,
            max_item: self.max_item,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;
    use std::path::Path;

    /// Regressão: um diretório com nome de CSV não é arquivo e não deve ser aceito.
    #[test]
    fn arguments_aceita_efd_ou_doc_e_rejeita_ambos_ou_nenhum() {
        let efd = Arguments::try_parse_from(["cruzamento-fiscal", "-e", "efd.csv"]).unwrap();
        assert_eq!(efd.efd_path.as_deref(), Some(Path::new("efd.csv")));
        assert!(efd.doc_path.is_none());
        assert_eq!(efd.opcoes_enriquecimento().max_char, 3000);
        assert_eq!(efd.opcoes_enriquecimento().max_info, 10);
        assert_eq!(efd.opcoes_enriquecimento().max_item, 10);

        let doc = Arguments::try_parse_from([
            "cruzamento-fiscal",
            "-d",
            "consolidado.csv",
            "-a",
            "--max-info",
            "5",
        ])
        .unwrap();
        assert_eq!(doc.doc_path.as_deref(), Some(Path::new("consolidado.csv")));
        assert!(doc.atualizar_origem);
        assert_eq!(doc.opcoes_enriquecimento().max_info, 5);

        let ex = Arguments::try_parse_from(["cruzamento-fiscal", "-X"]).unwrap();
        assert!(ex.exemplos);
        assert!(ex.efd_path.is_none() && ex.doc_path.is_none());

        assert!(Arguments::try_parse_from(["cruzamento-fiscal", "--exemplos"]).is_ok());
        assert!(Arguments::try_parse_from(["cruzamento-fiscal", "-e", "a.csv", "-X"]).is_err());
        assert!(Arguments::try_parse_from(["cruzamento-fiscal", "-d", "b.csv", "-X"]).is_err());
        assert!(Arguments::try_parse_from(["cruzamento-fiscal", "-A"]).is_err());
        assert!(Arguments::try_parse_from(["cruzamento-fiscal", "-A", "-d", "b.csv"]).is_err());
        assert!(Arguments::try_parse_from(["cruzamento-fiscal"]).is_err());
        assert!(
            Arguments::try_parse_from(["cruzamento-fiscal", "-e", "a.csv", "-d", "b.csv"]).is_err()
        );
    }

    #[test]
    fn cli_nao_possui_conflitos_de_flags_e_aceita_atalhos_curtos() {
        Arguments::command().debug_assert();

        let args = Arguments::try_parse_from([
            "cruzamento-fiscal",
            "-e",
            "efd.csv",
            "-D",
            "/tmp",
            "-s",
            "-A",
            "-a",
            "-n",
            "-m",
            "1500",
            "-i",
            "5",
            "-t",
            "3",
            "-c",
            "-E",
            "-k",
            "-x",
            "-v",
        ])
        .unwrap();

        assert_eq!(args.dir, Path::new("/tmp"));
        assert!(args.sem_enriquecer);
        assert!(args.chaves_ausentes);
        assert!(args.atualizar_origem);
        assert!(args.no_prompt);
        assert_eq!(args.max_char, 1500);
        assert_eq!(args.max_info, 5);
        assert_eq!(args.max_item, 3);
        assert!(args.clear);
        assert!(args.efd_keys);
        assert!(args.docs_keys);
        assert!(args.exibir_config);
        assert!(args.verbose);
    }
}
