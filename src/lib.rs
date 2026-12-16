//! Núcleo do cruzamento fiscal.
//!
//! `chave` tipifica e localiza chaves, `grafo` resolve a transitividade, `layout`
//! é a fonte única de colunas e tabelas, `efd` define o universo de auditoria,
//! `docs` retém e consolida as linhas e `enriquecer` agrega resumos e metadados.

mod chave;
mod cli;
mod cnpj;
mod cpf;
mod docs;
mod efd;
mod enriquecer;
mod erro;
mod grafo;
mod layout;
mod modelo;
mod utils;

pub use self::{
    chave::*, cli::*, cnpj::*, cpf::*, docs::*, efd::*, enriquecer::*, erro::*, grafo::*,
    layout::*, modelo::*, utils::*,
};

#[cfg(test)]
#[path = "tests/comum.rs"]
mod comum;

#[cfg(test)]
#[path = "tests/pipeline_tests.rs"]
mod pipeline_tests;

#[cfg(test)]
#[path = "tests/cenarios_complexos_tests.rs"]
mod cenarios_complexos_tests;
