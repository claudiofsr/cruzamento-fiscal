//! CNPJ: 12 caracteres alfanuméricos seguidos de 2 dígitos verificadores (NT 2026.004 / Módulo 11).

use serde::{Deserialize, Deserializer, Serialize, Serializer, de};
use std::{borrow::Borrow, fmt, str::FromStr};

use crate::{SpedError, SpedResult};

const CNPJ_LEN: usize = 14;
const CNPJ_BASE_LEN: usize = 12;

#[inline]
fn is_cnpj_separator(b: u8) -> bool {
    matches!(b, b'.' | b'/' | b'-' | b' ' | b'\t')
}

/// CNPJ em pilha (`Copy`, 14 bytes ASCII em caixa alta), suportando padrão numérico e
/// alfanumérico (`[0-9A-Z]{12}[0-9]{2}`, IN RFB nº 2.229/2024).
#[derive(Copy, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Cnpj([u8; CNPJ_LEN]);

impl Cnpj {
    /// Normaliza separadores e caixa alta para CNPJ estruturalmente válido (`12` alfanuméricos + `2` dígitos),
    /// preservando inclusive documentos históricos ou fictícios sem exigir DV válido.
    pub fn new(valor: &str) -> Option<Self> {
        if valor.trim().is_empty() {
            return None;
        }
        let mut buf = [0u8; CNPJ_LEN];
        let mut len = 0usize;

        for b in valor.bytes() {
            if is_cnpj_separator(b) {
                continue;
            }
            if len == CNPJ_LEN {
                return None;
            }
            let norm = if len < CNPJ_BASE_LEN {
                if b.is_ascii_alphanumeric() {
                    b.to_ascii_uppercase()
                } else {
                    return None;
                }
            } else if b.is_ascii_digit() {
                b
            } else {
                return None;
            };
            buf[len] = norm;
            len += 1;
        }

        (len == CNPJ_LEN).then_some(Self(buf))
    }

    /// Constrói `Cnpj` exigindo formato estrutural e dígitos verificadores válidos (Módulo 11).
    pub fn parse_valido(valor: &str) -> SpedResult<Self> {
        let cnpj = Self::new(valor).ok_or_else(|| SpedError::InvalidCnpj(valor.to_string()))?;
        if cnpj.dv_valido() {
            Ok(cnpj)
        } else {
            Err(SpedError::InvalidCnpj(valor.to_string()))
        }
    }

    /// Retorna os 14 caracteres limpos em caixa alta.
    #[inline]
    pub fn as_str(&self) -> &str {
        std::str::from_utf8(&self.0).unwrap_or_default()
    }

    /// CNPJ base (8 primeiros caracteres: `XXXXXXXX`).
    #[inline]
    pub fn base(&self) -> &str {
        &self.as_str()[..8]
    }

    /// CNPJ base formatado (`XX.XXX.XXX`).
    #[inline]
    pub fn base_formatada(&self) -> String {
        let s = self.as_str();
        format!("{}.{}.{}", &s[..2], &s[2..5], &s[5..8])
    }

    /// Ordem de estabelecimento (4 caracteres: posições `8..12`).
    #[inline]
    pub fn ordem(&self) -> &str {
        &self.as_str()[8..12]
    }

    /// Dígitos verificadores (posições `12..14`).
    #[inline]
    pub fn dv(&self) -> &str {
        &self.as_str()[12..14]
    }

    /// Formatação padrão `AA.AAA.AAA/AAAA-DD`.
    #[inline]
    pub fn formatado(&self) -> String {
        let s = self.as_str();
        format!(
            "{}.{}.{}/{}-{}",
            &s[..2],
            &s[2..5],
            &s[5..8],
            &s[8..12],
            &s[12..14]
        )
    }

    /// Verifica se não é sequência repetida e se os 2 DVs conferem.
    pub fn dv_valido(&self) -> bool {
        !self.0.windows(2).all(|w| w[0] == w[1])
            && (CNPJ_BASE_LEN..CNPJ_LEN).all(|i| self.0[i] == calcular_dv_cnpj(&self.0[..i]))
    }
}

/// DV do CNPJ em ASCII (`valor = byte - b'0'`, pesos `2..=9` cíclicos da direita para a esquerda).
pub fn calcular_dv_cnpj(base: &[u8]) -> u8 {
    let soma: u32 = base
        .iter()
        .rev()
        .zip((2..=9).cycle())
        .map(|(&byte, peso)| u32::from(byte.to_ascii_uppercase().saturating_sub(b'0')) * peso)
        .sum();

    match soma % 11 {
        0 | 1 => b'0',
        resto => b'0' + (11 - resto) as u8,
    }
}

/// Formata 14 caracteres alfanuméricos como `AA.AAA.AAA/AAAA-DD`; preserva qualquer outro valor.
pub fn formatar_cnpj(valor: &str) -> String {
    let trimmed = valor.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let mut buf = [0u8; CNPJ_LEN];
    let mut len = 0usize;

    for b in trimmed.bytes() {
        if is_cnpj_separator(b) {
            continue;
        }
        if len == CNPJ_LEN || !b.is_ascii_alphanumeric() {
            return trimmed.to_string();
        }
        buf[len] = b.to_ascii_uppercase();
        len += 1;
    }

    if len != CNPJ_LEN {
        return trimmed.to_string();
    }

    let s = std::str::from_utf8(&buf).unwrap_or(trimmed);
    format!(
        "{}.{}.{}/{}-{}",
        &s[..2],
        &s[2..5],
        &s[5..8],
        &s[8..12],
        &s[12..14]
    )
}

impl AsRef<str> for Cnpj {
    #[inline]
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl Borrow<str> for Cnpj {
    #[inline]
    fn borrow(&self) -> &str {
        self.as_str()
    }
}

impl FromStr for Cnpj {
    type Err = SpedError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::new(s).ok_or_else(|| SpedError::InvalidCnpj(s.to_string()))
    }
}

impl fmt::Display for Cnpj {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl fmt::Debug for Cnpj {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Cnpj({})", self.formatado())
    }
}

impl Serialize for Cnpj {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for Cnpj {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct CnpjVisitor;

        impl de::Visitor<'_> for CnpjVisitor {
            type Value = Cnpj;

            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("CNPJ de 14 caracteres")
            }

            fn visit_str<E: de::Error>(self, v: &str) -> Result<Self::Value, E> {
                Cnpj::new(v).ok_or_else(|| E::custom(format!("CNPJ invalido: {v}")))
            }
        }

        deserializer.deserialize_str(CnpjVisitor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cnpj_numerico_e_alfanumerico_valido() {
        let num = Cnpj::parse_valido("11.222.333/0001-81").unwrap();
        assert_eq!(num.as_str(), "11222333000181");
        assert_eq!(num.base(), "11222333");
        assert_eq!(num.base_formatada(), "11.222.333");
        assert_eq!(num.ordem(), "0001");
        assert_eq!(num.dv(), "81");
        assert_eq!(num.formatado(), "11.222.333/0001-81");

        let alnum = Cnpj::parse_valido("12.abc.345/0001-88").unwrap();
        assert_eq!(alnum.as_str(), "12ABC345000188");
        assert_eq!(alnum.formatado(), "12.ABC.345/0001-88");
        assert_eq!(alnum.base_formatada(), "12.ABC.345");
    }

    #[test]
    fn cnpj_rejeita_dv_incorreto_e_repetido() {
        assert!(Cnpj::parse_valido("00000000000000").is_err());
        assert!(Cnpj::parse_valido("11.222.333/0001-80").is_err());
        assert!(Cnpj::parse_valido("12.ABC.345/0001-00").is_err());
        assert!(Cnpj::new("123").is_none());
        assert!(Cnpj::new("12.ABC.345/0001-DE").is_none());

        assert_eq!(formatar_cnpj("12abc3450001de"), "12.ABC.345/0001-DE");
        assert_eq!(formatar_cnpj("123"), "123");
    }

    #[test]
    fn cnpj_serde_roundtrip() {
        let c = Cnpj::parse_valido("12ABC345000188").unwrap();
        let mut wtr = csv::WriterBuilder::new()
            .has_headers(false)
            .from_writer(Vec::new());
        wtr.serialize((c,)).unwrap();
        let bytes = wtr.into_inner().unwrap();
        assert_eq!(
            String::from_utf8(bytes.clone()).unwrap().trim(),
            "12ABC345000188"
        );

        let mut rdr = csv::ReaderBuilder::new()
            .has_headers(false)
            .from_reader(bytes.as_slice());
        let (back,): (Cnpj,) = rdr.deserialize().next().unwrap().unwrap();
        assert_eq!(back, c);
    }
}
