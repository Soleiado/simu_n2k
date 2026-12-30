//! Définition et codage/décodage des champs d'un PGN.

use serde::{Deserialize, Serialize};

use super::bits::{BitReader, BitWriter};

/// Valeur saisie par l'utilisateur pour un champ.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub enum FieldValue {
    /// Valeur numérique dans l'unité affichée (résolution/offset appliqués au codage).
    Number(f64),
    /// Code d'une table d'énumération (lookup).
    Lookup(u32),
    /// Texte (chaîne de caractères, ex. nom de navire, identifiants produit).
    Text(String),
    /// Octets bruts (ex. NAME 64 bits de la demande d'adresse).
    Raw(Vec<u8>),
}

/// Nature d'un champ.
#[derive(Clone, Copy)]
pub enum FieldKind {
    /// Champ numérique : bits, signe, résolution (valeur/bit) et offset.
    Number { bits: u8, signed: bool, resolution: f64, offset: f64 },
    /// Champ énuméré (lookup) : le code tient sur `bits` bits.
    Lookup { bits: u8 },
    /// Chaîne de caractères de `bytes` octets (padding 0x00/0xFF).
    String { bytes: usize },
    /// Bloc binaire de `bits` bits (multiple de 8).
    Binary { bits: u8 },
    /// Bits réservés (émis à 1), non présentés à l'utilisateur.
    Reserved { bits: u8 },
    /// Bits de réserve (émis à 0), non présentés à l'utilisateur.
    Spare { bits: u8 },
}

/// Définition d'un champ d'un PGN.
pub struct FieldDef {
    pub name: &'static str,
    /// Unité native (ex. « K » pour une température).
    pub unit: &'static str,
    pub kind: FieldKind,
    /// Table d'énumération `(libellé, code)` pour les champs Lookup.
    pub lookup: &'static [(&'static str, u32)],
    /// Vrai si le champ est une température : stockée en kelvin, affichée/saisie en °C.
    pub temperature_celsius: bool,
}

impl FieldDef {
    pub fn is_reserved(&self) -> bool {
        matches!(self.kind, FieldKind::Reserved { .. } | FieldKind::Spare { .. })
    }
}

/// Encode un champ dans le flux.
pub fn encode_field(w: &mut BitWriter, field: &FieldDef, value: &FieldValue) -> Result<(), String> {
    match field.kind {
        FieldKind::Reserved { bits } => {
            w.write_bits((1u64 << bits) - 1, bits);
        }
        FieldKind::Spare { bits } => {
            w.write_bits(0, bits);
        }
        FieldKind::Number { bits, signed, resolution, offset } => {
            let f = match value {
                FieldValue::Number(f) => *f,
                _ => return Err(format!("'{}' attend un nombre", field.name)),
            };
            let scaled = ((f - offset) / resolution).round();
            let raw = if scaled.is_nan() { 0 } else { scaled as i64 };
            if signed {
                let min = -(1i64 << (bits - 1));
                let max = (1i64 << (bits - 1)) - 1;
                let raw = raw.clamp(min, max);
                let mask = if bits == 64 { u64::MAX } else { (1u64 << bits) - 1 };
                let v = if raw < 0 {
                    (raw + (1i64 << bits)) as u64
                } else {
                    raw as u64
                };
                w.write_bits(v & mask, bits);
            } else {
                let max = if bits == 64 { u64::MAX } else { (1u64 << bits) - 1 };
                let raw = raw.clamp(0, max as i64) as u64;
                w.write_bits(raw, bits);
            }
        }
        FieldKind::Lookup { bits } => {
            let code = match value {
                FieldValue::Lookup(c) => *c,
                FieldValue::Number(f) => *f as u32,
                _ => return Err(format!("'{}' attend un choix", field.name)),
            };
            w.write_bits(code as u64, bits);
        }
        FieldKind::String { bytes } => {
            let s = match value {
                FieldValue::Text(s) => s.as_str(),
                FieldValue::Raw(b) => std::str::from_utf8(b).unwrap_or(""),
                _ => return Err(format!("'{}' attend un texte", field.name)),
            };
            let mut out = vec![0u8; bytes];
            let src = s.as_bytes();
            let n = src.len().min(bytes);
            out[..n].copy_from_slice(&src[..n]);
            w.write_bytes(&out);
        }
        FieldKind::Binary { bits } => {
            let bytes = (bits / 8) as usize;
            let b = match value {
                FieldValue::Raw(b) => b.as_slice(),
                FieldValue::Text(s) => s.as_bytes(),
                _ => return Err(format!("'{}' attend des octets", field.name)),
            };
            let mut out = vec![0u8; bytes];
            let n = b.len().min(bytes);
            out[..n].copy_from_slice(&b[..n]);
            w.write_bytes(&out);
        }
    }
    Ok(())
}

/// Décode un champ depuis le flux (utilisé pour l'affichage des messages reçus).
pub fn decode_field(r: &mut BitReader, field: &FieldDef) -> FieldValue {
    match field.kind {
        FieldKind::Reserved { bits } => {
            let _ = r.read_bits(bits);
            FieldValue::Raw(Vec::new())
        }
        FieldKind::Spare { bits } => {
            let _ = r.read_bits(bits);
            FieldValue::Raw(Vec::new())
        }
        FieldKind::Number { bits, signed, resolution, offset } => {
            let raw = r.read_bits(bits);
            let v = if signed {
                let sign = 1u64 << (bits - 1);
                let val = if raw & sign != 0 {
                    (raw as i128) - (1i128 << bits)
                } else {
                    raw as i128
                };
                val as f64 * resolution + offset
            } else {
                raw as f64 * resolution + offset
            };
            FieldValue::Number(v)
        }
        FieldKind::Lookup { bits } => {
            FieldValue::Lookup(r.read_bits(bits) as u32)
        }
        FieldKind::String { bytes } => {
            let b = r.read_bytes(bytes);
            let s = String::from_utf8_lossy(&trim_pad(&b)).to_string();
            FieldValue::Text(s)
        }
        FieldKind::Binary { bits } => {
            FieldValue::Raw(r.read_bytes((bits / 8) as usize))
        }
    }
}

/// Supprime le padding NMEA 2000 (0xFF et 0x00) en fin de chaîne.
fn trim_pad(b: &[u8]) -> &[u8] {
    let mut end = b.len();
    while end > 0 && (b[end - 1] == 0xFF || b[end - 1] == 0x00) {
        end -= 1;
    }
    &b[..end]
}
