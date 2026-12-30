//! Définitions des PGN intégrés (structure de champs conforme au standard NMEA 2000,
//! vérifiée contre la base de référence canboat).

use super::bits::BitWriter;
use super::field::{decode_field, encode_field, FieldDef, FieldKind, FieldValue};
use std::time::{SystemTime, UNIX_EPOCH};

// ---------------------------------------------------------------------------
// Tables d'énumération (lookup)
// ---------------------------------------------------------------------------

pub const DIRECTION_REFERENCE: &[(&str, u32)] = &[
    ("True", 0),
    ("Magnetic", 1),
    ("Error", 2),
];

pub const SYSTEM_TIME: &[(&str, u32)] = &[
    ("GPS", 0),
    ("GLONASS", 1),
    ("Radio Station", 2),
    ("Local Cesium clock", 3),
    ("Local Rubidium clock", 4),
    ("Local Crystal clock", 5),
];

pub const MAGNETIC_VARIATION: &[(&str, u32)] = &[
    ("Manual", 0),
    ("Automatic Chart", 1),
    ("Automatic Table", 2),
    ("Automatic Calculation", 3),
    ("WMM 2000", 4),
    ("WMM 2005", 5),
    ("WMM 2010", 6),
    ("WMM 2015", 7),
    ("WMM 2020", 8),
    ("WMM 2025", 9),
];

pub const WATER_REFERENCE: &[(&str, u32)] = &[
    ("Paddle wheel", 0),
    ("Pitot tube", 1),
    ("Doppler", 2),
    ("Correlation (ultrasound)", 3),
    ("Electro magnetic", 4),
];

pub const WIND_REFERENCE: &[(&str, u32)] = &[
    ("True (Ground/North)", 0),
    ("Magnetic", 1),
    ("Apparent", 2),
    ("True (Boat)", 3),
    ("True (Water)", 4),
];

pub const TEMPERATURE_SOURCE: &[(&str, u32)] = &[
    ("Sea", 0),
    ("Outside", 1),
    ("Inside", 2),
    ("Engine Room", 3),
    ("Main Cabin", 4),
    ("Live Well", 5),
    ("Bait Well", 6),
    ("Refrigeration", 7),
    ("Heating System", 8),
    ("Dew Point", 9),
    ("Apparent Wind Chill", 10),
    ("Theoretical Wind Chill", 11),
    ("Heat Index", 12),
    ("Freezer", 13),
    ("Exhaust Gas", 14),
    ("Shaft Seal", 15),
];

pub const HUMIDITY_SOURCE: &[(&str, u32)] = &[("Inside", 0), ("Outside", 1)];

pub const PRESSURE_SOURCE: &[(&str, u32)] = &[
    ("Atmospheric", 0),
    ("Water", 1),
    ("Steam", 2),
    ("Compressed Air", 3),
    ("Hydraulic", 4),
    ("Filter", 5),
    ("Altimeter Setting", 6),
    ("Oil", 7),
    ("Fuel", 8),
];

pub const TANK_TYPE: &[(&str, u32)] = &[
    ("Fuel", 0),
    ("Water", 1),
    ("Gray water", 2),
    ("Live well", 3),
    ("Oil", 4),
    ("Black water", 5),
];

pub const ENGINE_INSTANCE: &[(&str, u32)] =
    &[("Single / Dual Port", 0), ("Dual Starboard", 1)];

// --- Navigation / GNSS ---

pub const RESIDUAL_MODE: &[(&str, u32)] = &[
    ("Autonomous", 0),
    ("Differential enhanced", 1),
    ("Estimated", 2),
    ("Simulator", 3),
    ("Manual", 4),
];

pub const YES_NO: &[(&str, u32)] = &[("No", 0), ("Yes", 1)];

pub const BEARING_MODE: &[(&str, u32)] = &[("Great Circle", 0), ("Rhumbline", 1)];

pub const GNSS_MODE: &[(&str, u32)] = &[("1D", 0), ("2D", 1), ("3D", 2), ("Auto", 3)];

// --- AIS ---

pub const AIS_MESSAGE_ID: &[(&str, u32)] = &[
    ("Scheduled Class A position report", 1),
    ("Assigned scheduled Class A position report", 2),
    ("Interrogated Class A position report", 3),
    ("Base station report", 4),
    ("Static and voyage related data", 5),
    ("Binary addressed message", 6),
    ("Binary acknowledgement", 7),
    ("Binary broadcast message", 8),
    ("Standard SAR aircraft position report", 9),
    ("UTC/date inquiry", 10),
    ("UTC/date response", 11),
    ("Safety related addressed message", 12),
    ("Safety related acknowledgement", 13),
    ("Safety related broadcast message", 14),
    ("Interrogation", 15),
    ("Assignment mode command", 16),
    ("DGNSS broadcast binary message", 17),
    ("Standard Class B position report", 18),
    ("Extended Class B position report", 19),
    ("Data link management message", 20),
    ("ATON report", 21),
    ("Channel management", 22),
    ("Group assignment command", 23),
    ("Static data report", 24),
];

pub const REPEAT_INDICATOR: &[(&str, u32)] = &[
    ("Initial", 0),
    ("First retransmission", 1),
    ("Second retransmission", 2),
    ("Final retransmission", 3),
];

pub const POSITION_ACCURACY: &[(&str, u32)] = &[("Low", 0), ("High", 1)];

pub const RAIM_FLAG: &[(&str, u32)] = &[("not in use", 0), ("in use", 1)];

pub const TIME_STAMP: &[(&str, u32)] = &[
    ("Not available", 60),
    ("Manual input mode", 61),
    ("Dead reckoning mode", 62),
    ("Positioning system is inoperative", 63),
];

pub const AIS_TRANSCEIVER: &[(&str, u32)] = &[
    ("Channel A VDL reception", 0),
    ("Channel B VDL reception", 1),
    ("Channel A VDL transmission", 2),
    ("Channel B VDL transmission", 3),
    ("Own information not broadcast", 4),
    ("Reserved", 5),
];

pub const NAV_STATUS: &[(&str, u32)] = &[
    ("Under way using engine", 0),
    ("At anchor", 1),
    ("Not under command", 2),
    ("Restricted maneuverability", 3),
    ("Constrained by her draught", 4),
    ("Moored", 5),
    ("Aground", 6),
    ("Engaged in Fishing", 7),
    ("Under way sailing", 8),
    ("Hazardous material - High Speed", 9),
    ("Hazardous material - Wing in Ground", 10),
    ("Power-driven vessel towing astern", 11),
    ("Power-driven vessel pushing ahead or towing alongside", 12),
    ("AIS-SART", 14),
];

pub const AIS_SPECIAL_MANEUVER: &[(&str, u32)] = &[
    ("Not available", 0),
    ("Not engaged in special maneuver", 1),
    ("Engaged in special maneuver", 2),
    ("Reserved", 3),
];

pub const AIS_TYPE: &[(&str, u32)] = &[("SOTDMA", 0), ("CS", 1)];

pub const YES_NO_1BIT: &[(&str, u32)] = &[("No", 0), ("Yes", 1)];

pub const AIS_BAND: &[(&str, u32)] =
    &[("Top 525 kHz of marine band", 0), ("Entire marine band", 1)];

pub const AIS_MODE: &[(&str, u32)] = &[("Autonomous", 0), ("Assigned", 1)];

pub const AIS_COMMUNICATION_STATE: &[(&str, u32)] = &[("SOTDMA", 0), ("ITDMA", 1)];

pub const POSITION_FIX_DEVICE: &[(&str, u32)] = &[
    ("Default: undefined", 0),
    ("GPS", 1),
    ("GLONASS", 2),
    ("Combined GPS/GLONASS", 3),
    ("Loran-C", 4),
    ("Chayka", 5),
    ("Integrated navigation system", 6),
    ("Surveyed", 7),
    ("Galileo", 8),
];

pub const AVAILABLE: &[(&str, u32)] = &[("Available", 0), ("Not available", 1)];

pub const AIS_VERSION: &[(&str, u32)] = &[
    ("ITU-R M.1371-1", 0),
    ("ITU-R M.1371-3", 1),
    ("ITU-R M.1371-5", 2),
    ("ITU-R M.1371 future edition", 3),
];

pub const SHIP_TYPE: &[(&str, u32)] = &[
    ("Unavailable", 0),
    ("Wing In Ground", 20),
    ("Fishing", 30),
    ("Towing", 31),
    ("Towing >200m or >25m", 32),
    ("Dredging/underwater ops", 33),
    ("Diving ops", 34),
    ("Military ops", 35),
    ("Sailing", 36),
    ("Pleasure", 37),
    ("High speed craft", 40),
    ("Pilot vessel", 50),
    ("SAR", 51),
    ("Tug", 52),
    ("Port tender", 53),
    ("Anti-pollution", 54),
    ("Law enforcement", 55),
    ("Medical", 58),
    ("Passenger ship", 60),
    ("Cargo ship", 70),
    ("Tanker", 80),
    ("Other", 90),
];

pub const CERTIFICATION_LEVEL: &[(&str, u32)] = &[("Level A", 0), ("Level B", 1)];

// ---------------------------------------------------------------------------
// Définition de PGN
// ---------------------------------------------------------------------------

pub struct PgnDef {
    pub pgn: u32,
    pub name: &'static str,
    pub description: &'static str,
    pub priority: u8,
    pub interval_ms: u64,
    pub fields: &'static [FieldDef],
}

const fn num(bits: u8, signed: bool, resolution: f64, _unit: &'static str) -> FieldKind {
    FieldKind::Number { bits, signed, resolution, offset: 0.0 }
}

const fn lookup(bits: u8) -> FieldKind {
    FieldKind::Lookup { bits }
}

const fn reserved(bits: u8) -> FieldKind {
    FieldKind::Reserved { bits }
}

const fn spare(bits: u8) -> FieldKind {
    FieldKind::Spare { bits }
}

const fn bin(bits: u8) -> FieldKind {
    FieldKind::Binary { bits }
}

const fn strf(bytes: usize) -> FieldKind {
    FieldKind::String { bytes }
}

// Petites constructions pour alléger la lecture.
macro_rules! field {
    ($name:literal, $unit:literal, $kind:expr) => {
        FieldDef { name: $name, unit: $unit, kind: $kind, lookup: &[], temperature_celsius: false }
    };
}
macro_rules! tfield {
    ($name:literal, $unit:literal, $kind:expr) => {
        FieldDef { name: $name, unit: $unit, kind: $kind, lookup: &[], temperature_celsius: true }
    };
}
macro_rules! lfield {
    ($name:literal, $unit:literal, $kind:expr, $lookup:expr) => {
        FieldDef { name: $name, unit: $unit, kind: $kind, lookup: $lookup, temperature_celsius: false }
    };
}

pub static PGNS: &[PgnDef] = &[
    PgnDef {
        pgn: 60928,
        name: "ISO Address Claim",
        description: "Identity (NAME 64 bits) du nœud. Saisissez le NAME hexadécimal complet.",
        priority: 6,
        interval_ms: 0,
        fields: &[field!("NAME", "", bin(64))],
    },
    PgnDef {
        pgn: 126992,
        name: "System Time",
        description: "Date et heure du réseau.",
        priority: 3,
        interval_ms: 1000,
        fields: &[
            field!("SID", "", num(8, false, 1.0, "")),
            lfield!("Source", "", lookup(4), SYSTEM_TIME),
            field!("", "", reserved(4)),
            field!("Date", "j depuis 1970", num(16, false, 1.0, "")),
            field!("Time", "s depuis minuit", num(32, false, 0.0001, "")),
        ],
    },
    PgnDef {
        pgn: 127250,
        name: "Vessel Heading",
        description: "Cap du navire.",
        priority: 2,
        interval_ms: 100,
        fields: &[
            field!("SID", "", num(8, false, 1.0, "")),
            field!("Heading", "rad", num(16, false, 0.0001, "")),
            field!("Deviation", "rad", num(16, true, 0.0001, "")),
            field!("Variation", "rad", num(16, true, 0.0001, "")),
            lfield!("Reference", "", lookup(2), DIRECTION_REFERENCE),
            field!("", "", reserved(6)),
        ],
    },
    PgnDef {
        pgn: 127251,
        name: "Rate of Turn",
        description: "Vitesse angulaire (virage).",
        priority: 2,
        interval_ms: 100,
        fields: &[
            field!("SID", "", num(8, false, 1.0, "")),
            field!("Rate", "rad/s", num(32, true, 3.125e-8, "")),
            field!("", "", reserved(24)),
        ],
    },
    PgnDef {
        pgn: 127257,
        name: "Attitude",
        description: "Assiette (yaw, pitch, roll).",
        priority: 3,
        interval_ms: 1000,
        fields: &[
            field!("SID", "", num(8, false, 1.0, "")),
            field!("Yaw", "rad", num(16, true, 0.0001, "")),
            field!("Pitch", "rad", num(16, true, 0.0001, "")),
            field!("Roll", "rad", num(16, true, 0.0001, "")),
            field!("", "", reserved(8)),
        ],
    },
    PgnDef {
        pgn: 127258,
        name: "Magnetic Variation",
        description: "Déclinaison magnétique.",
        priority: 7,
        interval_ms: 1000,
        fields: &[
            field!("SID", "", num(8, false, 1.0, "")),
            lfield!("Source", "", lookup(4), MAGNETIC_VARIATION),
            field!("", "", reserved(4)),
            field!("Age of service", "j", num(16, false, 1.0, "")),
            field!("Variation", "rad", num(16, true, 0.0001, "")),
            field!("", "", reserved(16)),
        ],
    },
    PgnDef {
        pgn: 128259,
        name: "Speed, Water Referenced",
        description: "Vitesse eau / fond + type de sonde.",
        priority: 2,
        interval_ms: 1000,
        fields: &[
            field!("SID", "", num(8, false, 1.0, "")),
            field!("Speed Water Referenced", "m/s", num(16, false, 0.01, "")),
            field!("Speed Ground Referenced", "m/s", num(16, false, 0.01, "")),
            lfield!("Speed Water Referenced Type", "", lookup(8), WATER_REFERENCE),
            lfield!("Speed Direction", "", lookup(4), &[("Unavailable", 0), ("Ahead", 1), ("Reverse", 2)]),
            field!("", "", reserved(12)),
        ],
    },
    PgnDef {
        pgn: 128267,
        name: "Water Depth",
        description: "Profondeur d'eau.",
        priority: 3,
        interval_ms: 1000,
        fields: &[
            field!("SID", "", num(8, false, 1.0, "")),
            field!("Depth", "m", num(32, false, 0.01, "")),
            field!("Offset", "m", num(16, true, 0.001, "")),
            field!("Range", "m", num(8, false, 10.0, "")),
        ],
    },
    PgnDef {
        pgn: 129025,
        name: "Position, Rapid Update",
        description: "Position (lat/lon) en mise à jour rapide.",
        priority: 2,
        interval_ms: 100,
        fields: &[
            field!("Latitude", "deg", num(32, true, 1e-7, "")),
            field!("Longitude", "deg", num(32, true, 1e-7, "")),
        ],
    },
    PgnDef {
        pgn: 129026,
        name: "COG & SOG, Rapid Update",
        description: "Route fond et vitesse fond.",
        priority: 2,
        interval_ms: 250,
        fields: &[
            field!("SID", "", num(8, false, 1.0, "")),
            lfield!("COG Reference", "", lookup(2), DIRECTION_REFERENCE),
            field!("", "", reserved(6)),
            field!("COG", "rad", num(16, false, 0.0001, "")),
            field!("SOG", "m/s", num(16, false, 0.01, "")),
            field!("", "", reserved(16)),
        ],
    },
    PgnDef {
        pgn: 130306,
        name: "Wind Data",
        description: "Vitesse et angle du vent.",
        priority: 2,
        interval_ms: 100,
        fields: &[
            field!("SID", "", num(8, false, 1.0, "")),
            field!("Wind Speed", "m/s", num(16, false, 0.01, "")),
            field!("Wind Angle", "rad", num(16, false, 0.0001, "")),
            lfield!("Reference", "", lookup(3), WIND_REFERENCE),
            field!("", "", reserved(21)),
        ],
    },
    PgnDef {
        pgn: 130312,
        name: "Temperature",
        description: "Température (en kelvin).",
        priority: 5,
        interval_ms: 2000,
        fields: &[
            field!("SID", "", num(8, false, 1.0, "")),
            field!("Instance", "", num(8, false, 1.0, "")),
            lfield!("Source", "", lookup(8), TEMPERATURE_SOURCE),
            tfield!("Actual", "K", num(16, false, 0.01, "")),
            tfield!("Set", "K", num(16, false, 0.01, "")),
            field!("", "", reserved(8)),
        ],
    },
    PgnDef {
        pgn: 130313,
        name: "Humidity",
        description: "Humidité relative.",
        priority: 5,
        interval_ms: 2000,
        fields: &[
            field!("SID", "", num(8, false, 1.0, "")),
            field!("Instance", "", num(8, false, 1.0, "")),
            lfield!("Source", "", lookup(8), HUMIDITY_SOURCE),
            field!("Actual", "%", num(16, true, 0.004, "")),
            field!("Set", "%", num(16, true, 0.004, "")),
            field!("", "", reserved(8)),
        ],
    },
    PgnDef {
        pgn: 130314,
        name: "Actual Pressure",
        description: "Pression (ex. atmosphérique : ~101325 Pa).",
        priority: 5,
        interval_ms: 2000,
        fields: &[
            field!("SID", "", num(8, false, 1.0, "")),
            field!("Instance", "", num(8, false, 1.0, "")),
            lfield!("Source", "", lookup(8), PRESSURE_SOURCE),
            field!("Pressure", "Pa", num(32, true, 0.1, "")),
            field!("", "", reserved(8)),
        ],
    },
    PgnDef {
        pgn: 127488,
        name: "Engine Parameters, Rapid Update",
        description: "Régime moteur, pression de suralimentation, trim.",
        priority: 2,
        interval_ms: 100,
        fields: &[
            lfield!("Instance", "", lookup(8), ENGINE_INSTANCE),
            field!("Speed", "rpm", num(16, false, 0.25, "")),
            field!("Boost Pressure", "Pa", num(16, false, 100.0, "")),
            field!("Tilt/Trim", "%", num(8, true, 1.0, "")),
            field!("", "", reserved(16)),
        ],
    },
    PgnDef {
        pgn: 127505,
        name: "Fluid Level",
        description: "Niveau d'un réservoir.",
        priority: 6,
        interval_ms: 2500,
        fields: &[
            field!("Instance", "", num(4, false, 1.0, "")),
            lfield!("Type", "", lookup(4), TANK_TYPE),
            field!("Level", "%", num(16, true, 0.004, "")),
            field!("Capacity", "L", num(32, false, 0.1, "")),
            field!("", "", reserved(8)),
        ],
    },
    PgnDef {
        pgn: 127508,
        name: "Battery Status",
        description: "État d'une batterie.",
        priority: 6,
        interval_ms: 1500,
        fields: &[
            field!("Instance", "", num(8, false, 1.0, "")),
            field!("Voltage", "V", num(16, true, 0.01, "")),
            field!("Current", "A", num(16, true, 0.1, "")),
            tfield!("Temperature", "K", num(16, false, 0.01, "")),
            field!("SID", "", num(8, false, 1.0, "")),
        ],
    },
    PgnDef {
        pgn: 126996,
        name: "Product Information",
        description: "Informations produit (version, code, modèle).",
        priority: 6,
        interval_ms: 10_000,
        fields: &[
            field!("NMEA 2000 Version", "", num(16, false, 0.001, "")),
            field!("Product Code", "", num(16, false, 1.0, "")),
            field!("Model ID", "", strf(32)),
            field!("Software Version Code", "", strf(32)),
            field!("Model Version", "", strf(32)),
            field!("Model Serial Code", "", strf(32)),
            lfield!("Certification Level", "", lookup(8), CERTIFICATION_LEVEL),
            field!("Load Equivalency", "", num(8, false, 1.0, "")),
        ],
    },
    PgnDef {
        pgn: 127489,
        name: "Engine Parameters, Dynamic",
        description: "Paramètres moteur dynamiques.",
        priority: 2,
        interval_ms: 500,
        fields: &[
            lfield!("Instance", "", lookup(8), ENGINE_INSTANCE),
            field!("Oil pressure", "Pa", num(16, false, 100.0, "")),
            tfield!("Oil temperature", "K", num(16, false, 0.1, "")),
            tfield!("Temperature", "K", num(16, false, 0.01, "")),
            field!("Alternator Potential", "V", num(16, true, 0.01, "")),
            field!("Fuel Rate", "L/h", num(16, true, 0.1, "")),
            field!("Total Engine hours", "s", num(32, false, 1.0, "")),
            field!("Coolant Pressure", "Pa", num(16, false, 100.0, "")),
            field!("Fuel Pressure", "Pa", num(16, false, 1000.0, "")),
            field!("", "", reserved(8)),
            field!("Discrete Status 1", "", bin(16)),
            field!("Discrete Status 2", "", bin(16)),
            field!("Engine Load", "%", num(8, true, 1.0, "")),
            field!("Engine Torque", "%", num(8, true, 1.0, "")),
        ],
    },
    PgnDef {
        pgn: 128275,
        name: "Distance Log",
        description: "Journal de distance (log et trip).",
        priority: 6,
        interval_ms: 60_000,
        fields: &[
            field!("Date", "d", num(16, false, 1.0, "")),
            field!("Time", "s", num(32, false, 0.0001, "")),
            field!("Log", "m", num(32, false, 1.0, "")),
            field!("Trip Log", "m", num(32, false, 1.0, "")),
        ],
    },
    PgnDef {
        pgn: 129033,
        name: "Time & Date",
        description: "Date et heure locales.",
        priority: 3,
        interval_ms: 1000,
        fields: &[
            field!("Date", "d", num(16, false, 1.0, "")),
            field!("Time", "s", num(32, false, 0.0001, "")),
            field!("Local Offset", "min", num(16, true, 60.0, "")),
        ],
    },
    PgnDef {
        pgn: 129283,
        name: "Cross Track Error",
        description: "Écart de route (XTE).",
        priority: 3,
        interval_ms: 1000,
        fields: &[
            field!("SID", "", num(8, false, 1.0, "")),
            lfield!("XTE mode", "", lookup(4), RESIDUAL_MODE),
            field!("", "", reserved(2)),
            lfield!("Navigation Terminated", "", lookup(2), YES_NO),
            field!("XTE", "m", num(32, true, 0.01, "")),
            field!("", "", reserved(16)),
        ],
    },
    PgnDef {
        pgn: 129284,
        name: "Navigation Data",
        description: "Données de navigation (route active, waypoint).",
        priority: 6,
        interval_ms: 1000,
        fields: &[
            field!("SID", "", num(8, false, 1.0, "")),
            field!("Distance to Waypoint", "m", num(32, false, 0.01, "")),
            lfield!("Course/Bearing reference", "", lookup(2), DIRECTION_REFERENCE),
            lfield!("Perpendicular Crossed", "", lookup(2), YES_NO),
            lfield!("Arrival Circle Entered", "", lookup(2), YES_NO),
            lfield!("Calculation Type", "", lookup(2), BEARING_MODE),
            field!("ETA Time", "s", num(32, false, 0.0001, "")),
            field!("ETA Date", "d", num(16, false, 1.0, "")),
            field!("Bearing, Origin to Destination", "rad", num(16, false, 0.0001, "")),
            field!("Bearing, Position to Destination", "rad", num(16, false, 0.0001, "")),
            field!("Origin Waypoint Number", "", num(32, false, 1.0, "")),
            field!("Destination Waypoint Number", "", num(32, false, 1.0, "")),
            field!("Destination Latitude", "deg", num(32, true, 1e-7, "")),
            field!("Destination Longitude", "deg", num(32, true, 1e-7, "")),
            field!("Waypoint Closing Velocity", "m/s", num(16, true, 0.01, "")),
        ],
    },
    PgnDef {
        pgn: 129291,
        name: "Set & Drift, Rapid Update",
        description: "Courant (set) et dérive (drift).",
        priority: 3,
        interval_ms: 1000,
        fields: &[
            field!("SID", "", num(8, false, 1.0, "")),
            lfield!("Set Reference", "", lookup(2), DIRECTION_REFERENCE),
            field!("", "", reserved(6)),
            field!("Set", "rad", num(16, false, 0.0001, "")),
            field!("Drift", "m/s", num(16, false, 0.01, "")),
            field!("", "", reserved(16)),
        ],
    },
    PgnDef {
        pgn: 129539,
        name: "GNSS DOPs",
        description: "Dilutions de précision GNSS (HDOP/VDOP/TDOP).",
        priority: 3,
        interval_ms: 1000,
        fields: &[
            field!("SID", "", num(8, false, 1.0, "")),
            lfield!("Desired Mode", "", lookup(3), GNSS_MODE),
            lfield!("Actual Mode", "", lookup(3), GNSS_MODE),
            field!("", "", reserved(2)),
            field!("HDOP", "", num(16, true, 0.01, "")),
            field!("VDOP", "", num(16, true, 0.01, "")),
            field!("TDOP", "", num(16, true, 0.01, "")),
        ],
    },
    PgnDef {
        pgn: 129038,
        name: "AIS Class A Position Report",
        description: "Position AIS classe A (message 1).",
        priority: 4,
        interval_ms: 2000,
        fields: &[
            lfield!("Message ID", "", lookup(6), AIS_MESSAGE_ID),
            lfield!("Repeat Indicator", "", lookup(2), REPEAT_INDICATOR),
            field!("User ID (MMSI)", "", num(32, false, 1.0, "")),
            field!("Longitude", "deg", num(32, true, 1e-7, "")),
            field!("Latitude", "deg", num(32, true, 1e-7, "")),
            lfield!("Position Accuracy", "", lookup(1), POSITION_ACCURACY),
            lfield!("RAIM", "", lookup(1), RAIM_FLAG),
            lfield!("Time Stamp", "", lookup(6), TIME_STAMP),
            field!("COG", "rad", num(16, false, 0.0001, "")),
            field!("SOG", "m/s", num(16, false, 0.01, "")),
            field!("Communication State", "", num(19, false, 1.0, "")),
            lfield!("AIS Transceiver info", "", lookup(5), AIS_TRANSCEIVER),
            field!("Heading", "rad", num(16, false, 0.0001, "")),
            field!("Rate of Turn", "rad/s", num(16, true, 3.125e-5, "")),
            lfield!("Nav Status", "", lookup(4), NAV_STATUS),
            lfield!("Special Maneuver", "", lookup(2), AIS_SPECIAL_MANEUVER),
            field!("", "", reserved(2)),
            field!("", "", spare(3)),
            field!("", "", reserved(5)),
            field!("Sequence ID", "", num(8, false, 1.0, "")),
        ],
    },
    PgnDef {
        pgn: 129039,
        name: "AIS Class B Position Report",
        description: "Position AIS classe B (message 18).",
        priority: 4,
        interval_ms: 2000,
        fields: &[
            lfield!("Message ID", "", lookup(6), AIS_MESSAGE_ID),
            lfield!("Repeat Indicator", "", lookup(2), REPEAT_INDICATOR),
            field!("User ID (MMSI)", "", num(32, false, 1.0, "")),
            field!("Longitude", "deg", num(32, true, 1e-7, "")),
            field!("Latitude", "deg", num(32, true, 1e-7, "")),
            lfield!("Position Accuracy", "", lookup(1), POSITION_ACCURACY),
            lfield!("RAIM", "", lookup(1), RAIM_FLAG),
            lfield!("Time Stamp", "", lookup(6), TIME_STAMP),
            field!("COG", "rad", num(16, false, 0.0001, "")),
            field!("SOG", "m/s", num(16, false, 0.01, "")),
            field!("Communication State", "", num(19, false, 1.0, "")),
            lfield!("AIS Transceiver info", "", lookup(5), AIS_TRANSCEIVER),
            field!("Heading", "rad", num(16, false, 0.0001, "")),
            field!("", "", spare(8)),
            field!("", "", spare(2)),
            lfield!("Unit type", "", lookup(1), AIS_TYPE),
            lfield!("Integrated Display", "", lookup(1), YES_NO_1BIT),
            lfield!("DSC", "", lookup(1), YES_NO_1BIT),
            lfield!("Band", "", lookup(1), AIS_BAND),
            lfield!("Can handle Msg 22", "", lookup(1), YES_NO_1BIT),
            lfield!("AIS mode", "", lookup(1), AIS_MODE),
            lfield!("AIS communication state", "", lookup(1), AIS_COMMUNICATION_STATE),
            field!("", "", reserved(7)),
            field!("Sequence ID", "", num(8, false, 1.0, "")),
        ],
    },
    PgnDef {
        pgn: 129040,
        name: "AIS Class B Extended Position Report",
        description: "Position AIS classe B étendue (message 19).",
        priority: 4,
        interval_ms: 6000,
        fields: &[
            lfield!("Message ID", "", lookup(6), AIS_MESSAGE_ID),
            lfield!("Repeat Indicator", "", lookup(2), REPEAT_INDICATOR),
            field!("User ID (MMSI)", "", num(32, false, 1.0, "")),
            field!("Longitude", "deg", num(32, true, 1e-7, "")),
            field!("Latitude", "deg", num(32, true, 1e-7, "")),
            lfield!("Position Accuracy", "", lookup(1), POSITION_ACCURACY),
            lfield!("RAIM", "", lookup(1), RAIM_FLAG),
            lfield!("Time Stamp", "", lookup(6), TIME_STAMP),
            field!("COG", "rad", num(16, false, 0.0001, "")),
            field!("SOG", "m/s", num(16, false, 0.01, "")),
            field!("", "", spare(8)),
            field!("", "", spare(4)),
            field!("", "", reserved(4)),
            lfield!("Type of ship", "", lookup(8), SHIP_TYPE),
            field!("True Heading", "rad", num(16, false, 0.0001, "")),
            field!("", "", reserved(4)),
            lfield!("GNSS type", "", lookup(4), POSITION_FIX_DEVICE),
            field!("Length", "m", num(16, false, 0.1, "")),
            field!("Beam", "m", num(16, false, 0.1, "")),
            field!("Position ref Starboard", "m", num(16, false, 0.1, "")),
            field!("Position ref Bow", "m", num(16, false, 0.1, "")),
            field!("Name", "", strf(20)),
            lfield!("DTE", "", lookup(1), AVAILABLE),
            lfield!("AIS mode", "", lookup(1), AIS_MODE),
            field!("", "", spare(4)),
            lfield!("AIS Transceiver info", "", lookup(5), AIS_TRANSCEIVER),
            field!("", "", reserved(5)),
        ],
    },
    PgnDef {
        pgn: 129794,
        name: "AIS Class A Static & Voyage Data",
        description: "Données statiques/voyage AIS classe A (message 5).",
        priority: 6,
        interval_ms: 6000,
        fields: &[
            lfield!("Message ID", "", lookup(6), AIS_MESSAGE_ID),
            lfield!("Repeat Indicator", "", lookup(2), REPEAT_INDICATOR),
            field!("User ID (MMSI)", "", num(32, false, 1.0, "")),
            field!("IMO number", "", num(32, false, 1.0, "")),
            field!("Callsign", "", strf(7)),
            field!("Name", "", strf(20)),
            lfield!("Type of ship", "", lookup(8), SHIP_TYPE),
            field!("Length", "m", num(16, false, 0.1, "")),
            field!("Beam", "m", num(16, false, 0.1, "")),
            field!("Position ref Starboard", "m", num(16, false, 0.1, "")),
            field!("Position ref Bow", "m", num(16, false, 0.1, "")),
            field!("ETA Date", "d", num(16, false, 1.0, "")),
            field!("ETA Time", "s", num(32, false, 0.0001, "")),
            field!("Draft", "m", num(16, false, 0.01, "")),
            field!("Destination", "", strf(20)),
            lfield!("AIS version indicator", "", lookup(2), AIS_VERSION),
            lfield!("GNSS type", "", lookup(4), POSITION_FIX_DEVICE),
            lfield!("DTE", "", lookup(1), AVAILABLE),
            field!("", "", reserved(1)),
            lfield!("AIS Transceiver info", "", lookup(5), AIS_TRANSCEIVER),
            field!("", "", reserved(3)),
            field!("Sequence ID", "", num(8, false, 1.0, "")),
        ],
    },
    PgnDef {
        pgn: 129809,
        name: "AIS Class B Static Data Part A",
        description: "Données statiques AIS classe B (message 24 partie A).",
        priority: 6,
        interval_ms: 6000,
        fields: &[
            lfield!("Message ID", "", lookup(6), AIS_MESSAGE_ID),
            lfield!("Repeat Indicator", "", lookup(2), REPEAT_INDICATOR),
            field!("User ID (MMSI)", "", num(32, false, 1.0, "")),
            field!("Name", "", strf(20)),
            lfield!("AIS Transceiver info", "", lookup(5), AIS_TRANSCEIVER),
            field!("", "", reserved(3)),
            field!("Sequence ID", "", num(8, false, 1.0, "")),
        ],
    },
    PgnDef {
        pgn: 129810,
        name: "AIS Class B Static Data Part B",
        description: "Données statiques AIS classe B (message 24 partie B).",
        priority: 6,
        interval_ms: 6000,
        fields: &[
            lfield!("Message ID", "", lookup(6), AIS_MESSAGE_ID),
            lfield!("Repeat Indicator", "", lookup(2), REPEAT_INDICATOR),
            field!("User ID (MMSI)", "", num(32, false, 1.0, "")),
            lfield!("Type of ship", "", lookup(8), SHIP_TYPE),
            field!("Vendor ID", "", strf(7)),
            field!("Callsign", "", strf(7)),
            field!("Length", "m", num(16, false, 0.1, "")),
            field!("Beam", "m", num(16, false, 0.1, "")),
            field!("Position ref Starboard", "m", num(16, false, 0.1, "")),
            field!("Position ref Bow", "m", num(16, false, 0.1, "")),
            field!("Mothership User ID", "", num(32, false, 1.0, "")),
            field!("", "", reserved(2)),
            field!("", "", spare(2)),
            lfield!("GNSS type", "", lookup(4), POSITION_FIX_DEVICE),
            lfield!("AIS Transceiver info", "", lookup(5), AIS_TRANSCEIVER),
            field!("", "", reserved(3)),
            field!("Sequence ID", "", num(8, false, 1.0, "")),
        ],
    },
];

/// Recherche une définition de PGN.
pub fn def(pgn: u32) -> Option<&'static PgnDef> {
    PGNS.iter().find(|d| d.pgn == pgn)
}

pub fn all_defs() -> &'static [PgnDef] {
    PGNS
}

/// Échantillonne une valeur système (jours depuis 1970 / secondes depuis minuit).
fn system_time_fields() -> Vec<FieldValue> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let days = (now.as_secs() / 86400) as f64;
    let secs = (now.as_secs() % 86400) as f64 + (now.subsec_millis() as f64 / 1000.0);
    vec![
        FieldValue::Number(0.0),
        FieldValue::Lookup(0),
        FieldValue::Number(days),
        FieldValue::Number(secs),
    ]
}

/// Valeur générique par défaut (0 / « » / choix 0) pour chaque champ non réservé.
fn generic_defaults(d: &PgnDef) -> Vec<FieldValue> {
    d.fields
        .iter()
        .filter(|f| !f.is_reserved())
        .map(|f| match f.kind {
            FieldKind::Number { .. } => FieldValue::Number(0.0),
            FieldKind::Lookup { .. } => FieldValue::Lookup(0),
            FieldKind::String { .. } => FieldValue::Text(String::new()),
            FieldKind::Binary { bits } => FieldValue::Raw(vec![0; (bits / 8) as usize]),
            FieldKind::Reserved { .. } | FieldKind::Spare { .. } => unreachable!(),
        })
        .collect()
}

/// Valeurs par défaut raisonnables pour un PGN intégré (ordre des champs non réservés).
pub fn default_values(pgn: u32) -> Option<Vec<FieldValue>> {
    Some(match pgn {
        60928 => vec![FieldValue::Raw(vec![0; 8])],
        126992 => system_time_fields(),
        127250 => vec![
            FieldValue::Number(0.0),
            FieldValue::Number(0.0),
            FieldValue::Number(0.0),
            FieldValue::Number(0.0),
            FieldValue::Lookup(0),
        ],
        127251 => vec![FieldValue::Number(0.0), FieldValue::Number(0.0)],
        127257 => vec![
            FieldValue::Number(0.0),
            FieldValue::Number(0.0),
            FieldValue::Number(0.0),
            FieldValue::Number(0.0),
        ],
        127258 => vec![
            FieldValue::Number(0.0),
            FieldValue::Lookup(0),
            FieldValue::Number(0.0),
            FieldValue::Number(0.0),
        ],
        128259 => vec![
            FieldValue::Number(0.0),
            FieldValue::Number(0.0),
            FieldValue::Number(0.0),
            FieldValue::Lookup(0),
            FieldValue::Lookup(1),
        ],
        128267 => vec![
            FieldValue::Number(0.0),
            FieldValue::Number(0.0),
            FieldValue::Number(0.0),
            FieldValue::Number(0.0),
        ],
        129025 => vec![FieldValue::Number(46.0), FieldValue::Number(-2.0)],
        129026 => vec![
            FieldValue::Number(0.0),
            FieldValue::Lookup(0),
            FieldValue::Number(0.0),
            FieldValue::Number(5.0),
        ],
        130306 => vec![
            FieldValue::Number(0.0),
            FieldValue::Number(5.0),
            FieldValue::Number(0.0),
            FieldValue::Lookup(2),
        ],
        130312 => vec![
            FieldValue::Number(0.0),
            FieldValue::Number(0.0),
            FieldValue::Lookup(0),
            FieldValue::Number(293.15),
            FieldValue::Number(293.15),
        ],
        130313 => vec![
            FieldValue::Number(0.0),
            FieldValue::Number(0.0),
            FieldValue::Lookup(0),
            FieldValue::Number(60.0),
            FieldValue::Number(60.0),
        ],
        130314 => vec![
            FieldValue::Number(0.0),
            FieldValue::Number(0.0),
            FieldValue::Lookup(0),
            FieldValue::Number(101_325.0),
        ],
        127488 => vec![
            FieldValue::Lookup(0),
            FieldValue::Number(0.0),
            FieldValue::Number(0.0),
            FieldValue::Number(0.0),
        ],
        127505 => vec![
            FieldValue::Number(0.0),
            FieldValue::Lookup(0),
            FieldValue::Number(50.0),
            FieldValue::Number(100.0),
        ],
        127508 => vec![
            FieldValue::Number(0.0),
            FieldValue::Number(12.6),
            FieldValue::Number(0.0),
            FieldValue::Number(293.15),
            FieldValue::Number(0.0),
        ],
        126996 => vec![
            FieldValue::Number(2101.0), // version NMEA 2000 (2.101)
            FieldValue::Number(1000.0), // code produit
            FieldValue::Text("SIMU-N2K".to_string()),
            FieldValue::Text("1.0.0".to_string()),
            FieldValue::Text("1.0".to_string()),
            FieldValue::Text("00001".to_string()),
            FieldValue::Lookup(0), // niveau A
            FieldValue::Number(1.0), // load equivalency
        ],
        129038 => vec![
            FieldValue::Lookup(1), // Message ID = Scheduled Class A position report
            FieldValue::Lookup(0),
            FieldValue::Number(123_456_789.0),
            FieldValue::Number(-2.0),
            FieldValue::Number(46.0),
            FieldValue::Lookup(1),  // Position Accuracy = High
            FieldValue::Lookup(1),  // RAIM
            FieldValue::Lookup(60), // Time Stamp = Not available
            FieldValue::Number(0.0),
            FieldValue::Number(5.0),
            FieldValue::Number(0.0), // Communication State
            FieldValue::Lookup(0),
            FieldValue::Number(0.0), // Heading
            FieldValue::Number(0.0), // Rate of Turn
            FieldValue::Lookup(0),   // Nav Status
            FieldValue::Lookup(0),   // Special Maneuver
            FieldValue::Number(0.0), // Sequence ID
        ],
        129039 => vec![
            FieldValue::Lookup(18), // Message ID = Standard Class B position report
            FieldValue::Lookup(0),
            FieldValue::Number(123_456_789.0),
            FieldValue::Number(-2.0),
            FieldValue::Number(46.0),
            FieldValue::Lookup(1),
            FieldValue::Lookup(1),
            FieldValue::Lookup(60),
            FieldValue::Number(0.0),
            FieldValue::Number(5.0),
            FieldValue::Number(0.0),
            FieldValue::Lookup(0),
            FieldValue::Number(0.0),
            FieldValue::Lookup(0), // Unit type = SOTDMA
            FieldValue::Lookup(1), // Integrated Display = Yes
            FieldValue::Lookup(0), // DSC = No
            FieldValue::Lookup(0), // Band
            FieldValue::Lookup(0), // Can handle Msg 22
            FieldValue::Lookup(0), // AIS mode = Autonomous
            FieldValue::Lookup(0), // AIS communication state
            FieldValue::Number(0.0),
        ],
        _ => return def(pgn).map(generic_defaults),
    })
}

/// Encode les valeurs en octets de données (padding 0xFF si < 8 octets).
pub fn encode(pgn_def: &PgnDef, values: &[FieldValue]) -> Result<Vec<u8>, String> {
    let mut w = BitWriter::new();
    let mut vi = 0usize;
    for f in pgn_def.fields {
        match f.kind {
            // NMEA 2000 : bits réservés = 1, bits « spare » = 0
            FieldKind::Reserved { bits } => w.write_bits((1u64 << bits) - 1, bits),
            FieldKind::Spare { bits } => w.write_bits(0, bits),
            _ => {
                let v = values
                    .get(vi)
                    .ok_or_else(|| format!("valeur manquante pour '{}'", f.name))?;
                encode_field(&mut w, f, v)?;
                vi += 1;
            }
        }
    }
    let mut data = w.data;
    // Trame simple : complète à 8 octets. Fast-packet : laisse la longueur telle quelle.
    while data.len() < 8 {
        data.push(0xFF);
    }
    Ok(data)
}

fn reserved_bits(f: &FieldDef) -> u8 {
    match f.kind {
        FieldKind::Reserved { bits } | FieldKind::Spare { bits } => bits,
        _ => 0,
    }
}

/// Décode les données en valeurs de champs (affichage). Les réservés sont ignorés.
pub fn decode(pgn_def: &PgnDef, data: &[u8]) -> Vec<FieldValue> {
    let mut r = super::bits::BitReader::new(data);
    let mut out = Vec::new();
    for f in pgn_def.fields {
        if f.is_reserved() {
            let _ = r.read_bits(reserved_bits(f));
        } else {
            out.push(decode_field(&mut r, f));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_decode_position_rapid_update() {
        // 129025 : Latitude (32 signés, 1e-7) puis Longitude (32 signés, 1e-7).
        let d = def(129025).unwrap();
        let values = vec![FieldValue::Number(46.0), FieldValue::Number(-2.0)];
        let data = encode(d, &values).unwrap();
        assert_eq!(
            data,
            vec![0x00, 0x0B, 0x6B, 0x1B, 0x00, 0xD3, 0xCE, 0xFE]
        );
        let decoded = decode(d, &data);
        if let FieldValue::Number(v) = decoded[0] {
            assert!((v - 46.0).abs() < 1e-6, "latitude {v}");
        } else {
            panic!("latitude non numérique");
        }
        if let FieldValue::Number(v) = decoded[1] {
            assert!((v + 2.0).abs() < 1e-6, "longitude {v}");
        } else {
            panic!("longitude non numérique");
        }
    }

    #[test]
    fn encode_vessel_heading() {
        // 127250 : SID(8), Heading(16,0.0001), Deviation(16), Variation(16), Ref(2), Réservé(6).
        let d = def(127250).unwrap();
        let values = vec![
            FieldValue::Number(0.0),
            FieldValue::Number(1.5708), // ~90° en radians
            FieldValue::Number(0.0),
            FieldValue::Number(0.0),
            FieldValue::Lookup(0),
        ];
        let data = encode(d, &values).unwrap();
        assert_eq!(data.len(), 8);
        // heading brut = 15708 = 0x3D5C, stocké en petit-boutiste sur les octets 1..3
        assert_eq!(data[1], 0x5C);
        assert_eq!(data[2], 0x3D);
        // dernier octet : 2 bits de référence (0 = True) + 6 bits réservés (= 1)
        assert_eq!(data[7], 0xFC);
        let decoded = decode(d, &data);
        if let FieldValue::Number(v) = decoded[1] {
            assert!((v - 1.5708).abs() < 1e-3, "heading {v}");
        }
    }

    #[test]
    fn all_pgns_encode_correct_length() {
        for d in PGNS {
            if let Some(values) = default_values(d.pgn) {
                let data = encode(d, &values).unwrap_or_else(|e| panic!("PGN {} : {e}", d.pgn));
                let total_bits: u32 = d
                    .fields
                    .iter()
                    .map(|f| match f.kind {
                        FieldKind::Reserved { bits } | FieldKind::Spare { bits } => bits as u32,
                        FieldKind::Number { bits, .. } => bits as u32,
                        FieldKind::Lookup { bits } => bits as u32,
                        FieldKind::String { bytes } => bytes as u32 * 8,
                        FieldKind::Binary { bits } => bits as u32,
                    })
                    .sum();
                assert_eq!(total_bits % 8, 0, "PGN {} : bits non alignés", d.pgn);
                let expected = ((total_bits / 8) as usize).max(8);
                assert_eq!(data.len(), expected, "PGN {}", d.pgn);
                // l'aller-retour décode le bon nombre de champs
                let decoded = decode(d, &data);
                let nfields = d.fields.iter().filter(|f| !f.is_reserved()).count();
                assert_eq!(decoded.len(), nfields, "PGN {}", d.pgn);
            }
        }
    }
}
