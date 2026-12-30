//! Configuration de la simulation (sérialisable en JSON).

use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::n2k::field::FieldValue;
use crate::n2k::message::N2kMessage;
use crate::n2k::pgn;
use crate::sim::SimState;

pub const CONFIG_PATH: &str = "simu_n2k_config.json";
pub const DEFAULT_SOURCE: u8 = 35; // adresse source NMEA 2000 typique (0x23)

/// Mode de variation d'une valeur.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum VariationMode {
    #[default]
    None,
    /// Oscillation sinusoïdale autour de la valeur de base.
    Sine,
    /// Bruit (saut aléatoire) autour de la valeur de base.
    Noise,
    /// Rampe en dent de scie (compteurs, distances…).
    Sawtooth,
    /// Marche aléatoire bornée.
    Walk,
}

/// Paramètres de variation d'un champ numérique.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub struct Variation {
    pub mode: VariationMode,
    /// Amplitude : écart max (Sine/Noise/Sawtooth), borne/pas (Walk).
    pub amplitude: f64,
    /// Période : oscillation (Sine), durée de rampe (Sawtooth), pas de temps
    /// (Noise), intervalle de pas (Walk).
    pub period_s: f64,
}

impl Default for Variation {
    fn default() -> Self {
        Self { mode: VariationMode::None, amplitude: 0.0, period_s: 10.0 }
    }
}

/// Identifiant unique d'une instance de PGN (pour distinguer les variations
/// de deux PGN identiques, ex. deux réservoirs).
fn new_id() -> u64 {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos() as u64;
    nanos.max(1) // évite 0, réservé aux anciennes configs à re-normaliser
}

/// Réglage d'un PGN à émettre.
#[derive(Serialize, Deserialize, Clone)]
pub struct PgnSetting {
    pub pgn: u32,
    pub enabled: bool,
    pub source: u8,
    pub priority: u8,
    pub destination: u8,
    pub interval_ms: u64,
    pub values: Vec<FieldValue>,
    /// Variations (parallèle à `values`), une par champ non réservé.
    #[serde(default)]
    pub variations: Vec<Variation>,
    /// PGN personnalisé : données brutes (8 octets hexadécimaux).
    pub custom: bool,
    pub custom_data: [u8; 8],
    /// Identifiant unique interne.
    #[serde(default)]
    pub id: u64,
}

impl PgnSetting {
    pub fn from_def(d: &pgn::PgnDef, source: u8) -> Self {
        let values = pgn::default_values(d.pgn).unwrap_or_default();
        let variations = vec![Variation::default(); values.len()];
        PgnSetting {
            pgn: d.pgn,
            enabled: true,
            source,
            priority: d.priority,
            destination: 0xFF,
            interval_ms: d.interval_ms.max(100),
            values,
            variations,
            custom: false,
            custom_data: [0; 8],
            id: new_id(),
        }
    }

    pub fn custom_pgn(source: u8) -> Self {
        PgnSetting {
            pgn: 0,
            enabled: false,
            source,
            priority: 3,
            destination: 0xFF,
            interval_ms: 1000,
            values: Vec::new(),
            variations: Vec::new(),
            custom: true,
            custom_data: [0xFF; 8],
            id: new_id(),
        }
    }

    /// Remet en cohérence `variations` avec `values` (après un chargement).
    pub fn normalize(&mut self) {
        if self.id == 0 {
            self.id = new_id();
        }
        self.variations.resize(self.values.len(), Variation::default());
    }

    /// Valeurs des champs avec variations appliquées.
    pub fn varied_values(&self, def: &pgn::PgnDef, sim: &mut SimState) -> Vec<FieldValue> {
        let mut out = Vec::with_capacity(self.values.len());
        let mut vi = 0usize;
        for f in def.fields {
            if f.is_reserved() {
                continue;
            }
            let val = self
                .values
                .get(vi)
                .cloned()
                .unwrap_or(FieldValue::Number(0.0));
            let var = self.variations.get(vi);
            let varied = match (&val, var) {
                (FieldValue::Number(base), Some(v)) if v.mode != VariationMode::None => {
                    FieldValue::Number(sim.vary(*base, v, (self.id, vi)))
                }
                _ => val,
            };
            out.push(varied);
            vi += 1;
        }
        out
    }

    /// Construit le message NMEA 2000 correspondant (valeurs variées).
    pub fn build_message(&self, sim: &mut SimState) -> Result<N2kMessage, String> {
        let data = if self.custom {
            self.custom_data.to_vec()
        } else {
            match pgn::def(self.pgn) {
                Some(d) => {
                    let values = self.varied_values(d, sim);
                    pgn::encode(d, &values)?
                }
                None => return Err(format!("PGN {} inconnu", self.pgn)),
            }
        };
        Ok(N2kMessage {
            priority: self.priority & 0x07,
            pgn: self.pgn,
            destination: self.destination,
            source: self.source,
            data,
        })
    }

    /// Libellé court pour l'affichage.
    pub fn label(&self) -> String {
        if self.custom {
            format!("Personnalisé — PGN {}", self.pgn)
        } else {
            match pgn::def(self.pgn) {
                Some(d) => format!("{} ({})", d.name, d.pgn),
                None => format!("PGN {}", self.pgn),
            }
        }
    }
}

/// Configuration globale.
#[derive(Serialize, Deserialize, Clone)]
pub struct SimConfig {
    pub mode: String, // "actisense" | "loopback"
    pub port_name: String,
    pub baud_rate: u32,
    pub default_source: u8,
    pub transmit_enabled: bool,
    pub pgns: Vec<PgnSetting>,
}

impl SimConfig {
    pub fn default() -> Self {
        let src = DEFAULT_SOURCE;
        // Ordre choisi pour une démo vivante ; les PGN non essentiels sont désactivés.
        let enabled: &[u32] = &[
            129025, 129026, 127250, 128259, 128267, 130306, 130312, 130314, 127505, 127508,
            126992,
        ];
        let disabled: &[u32] = &[
            127251, 127257, 127258, 130313, 127488, 60928,
        ];
        let mut pgns = Vec::new();
        for &p in enabled {
            if let Some(d) = pgn::def(p) {
                pgns.push(PgnSetting::from_def(d, src));
            }
        }
        for &p in disabled {
            if let Some(d) = pgn::def(p) {
                let mut s = PgnSetting::from_def(d, src);
                s.enabled = false;
                pgns.push(s);
            }
        }
        pgns.push(PgnSetting::custom_pgn(src));

        SimConfig {
            mode: "loopback".to_string(),
            port_name: String::new(),
            baud_rate: 115_200,
            default_source: src,
            transmit_enabled: false,
            pgns,
        }
    }

    /// Sauvegarde dans un fichier JSON.
    pub fn save(&self, path: &str) -> Result<(), String> {
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(path, json).map_err(|e| e.to_string())
    }

    /// Charge depuis un fichier JSON.
    pub fn load(path: &str) -> Result<Self, String> {
        let raw = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        let mut cfg: Self = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
        for ps in &mut cfg.pgns {
            ps.normalize();
        }
        Ok(cfg)
    }
}
