//! Message NMEA 2000 et reconstruction de l'identifiant CAN 29 bits.

/// Un message NMEA 2000 (trame simple, jusqu'à 8 octets de données).
#[derive(Clone, Debug, PartialEq)]
pub struct N2kMessage {
    /// Priorité (0..7, 0 = plus haute priorité).
    pub priority: u8,
    /// Parameter Group Number (18 bits utiles).
    pub pgn: u32,
    /// Adresse de destination (0xFF = broadcast / globale).
    pub destination: u8,
    /// Adresse source (0..0xFC).
    pub source: u8,
    /// Données (jusqu'à 223 octets en fast-packet, sinon 8 octets).
    pub data: Vec<u8>,
}

/// PGNs du transport ISO (fast-packet).
pub const PGN_TP_CM: u32 = 60416; // Connection Management (annonce broadcast, BAM)
pub const PGN_TP_DT: u32 = 60160; // Data Transfer

impl N2kMessage {
    /// Taille maximale d'une trame simple.
    pub const MAX_SINGLE_FRAME: usize = 8;
    /// Taille maximale d'un message fast-packet (broadcast, BAM).
    pub const MAX_FASTPACKET: usize = 223;

    /// Vrai si le message doit être émis en fast-packet (plus de 8 octets).
    pub fn is_fast_packet(&self) -> bool {
        self.data.len() > Self::MAX_SINGLE_FRAME
    }

    /// Nombre de trames CAN nécessaires (1 si trame simple).
    pub fn frame_count(&self) -> usize {
        if !self.is_fast_packet() {
            1
        } else {
            1 + (self.data.len() - 2).div_ceil(7)
        }
    }

    /// Découpe en une ou plusieurs trames CAN.
    ///
    /// `seq` est l'identifiant de séquence fast-packet (3 bits, 0..7) ; il doit
    /// être différent d'un message à l'autre. Pour une trame simple, retourne la
    /// trame elle-même ; pour un fast-packet, retourne les trames du transport ISO
    /// (BAM : 60416 puis 60160).
    pub fn to_frames(&self, seq: u8) -> Vec<N2kMessage> {
        assert!(
            self.data.len() <= Self::MAX_FASTPACKET,
            "message fast-packet trop grand ({} > {} octets)",
            self.data.len(),
            Self::MAX_FASTPACKET
        );
        if !self.is_fast_packet() {
            return vec![self.clone()];
        }
        let n = self.data.len();
        let seq = seq & 0x07;
        let mut frames = Vec::new();

        // Trame 1 : PGN 60416 (annonce broadcast) — 6 octets d'en-tête + 2 de données.
        let size = (3 + n) as u16;
        let mut f0 = Vec::with_capacity(8);
        f0.push(seq << 5); // contrôle : compteur de trame 0 + séquence
        f0.push((size & 0xFF) as u8);
        f0.push(((size >> 8) & 0xFF) as u8);
        f0.push((self.pgn & 0xFF) as u8);
        f0.push(((self.pgn >> 8) & 0xFF) as u8);
        f0.push(((self.pgn >> 16) & 0xFF) as u8);
        f0.push(self.data.first().copied().unwrap_or(0xFF));
        f0.push(self.data.get(1).copied().unwrap_or(0xFF));
        frames.push(N2kMessage {
            priority: self.priority,
            pgn: PGN_TP_CM,
            destination: 0xFF,
            source: self.source,
            data: f0,
        });

        // Trames suivantes : PGN 60160, 7 octets de données chacune.
        let mut idx = 2usize;
        let mut counter = 1u8;
        while idx < n {
            let mut d = Vec::with_capacity(8);
            d.push((seq << 5) | (counter & 0x1F));
            while d.len() < 8 && idx < n {
                d.push(self.data[idx]);
                idx += 1;
            }
            while d.len() < 8 {
                d.push(0xFF);
            }
            frames.push(N2kMessage {
                priority: self.priority,
                pgn: PGN_TP_DT,
                destination: 0xFF,
                source: self.source,
                data: d,
            });
            counter += 1;
        }
        frames
    }

    /// PDU Format (octet de poids fort du PGN, hors EDP/DP).
    pub fn pdu_format(&self) -> u8 {
        ((self.pgn >> 8) & 0xFF) as u8
    }

    /// PDU Specific (octet de poids faible du PGN).
    pub fn pdu_specific(&self) -> u8 {
        (self.pgn & 0xFF) as u8
    }

    /// Vrai si c'est un PGN PDU2 (non adressé, destination = groupe).
    pub fn is_pdu2(&self) -> bool {
        self.pdu_format() >= 0xF0
    }

    /// Reconstitution de l'identifiant CAN 29 bits (affichage / compat SocketCAN).
    pub fn can_id(&self) -> u32 {
        let prio = (self.priority & 0x07) as u32;
        let edp = (self.pgn >> 17) & 0x1;
        let dp = (self.pgn >> 16) & 0x1;
        let pf = self.pdu_format() as u32;
        let ps = if self.is_pdu2() {
            self.pdu_specific() as u32
        } else {
            self.destination as u32
        };
        (prio << 26) | (edp << 25) | (dp << 24) | (pf << 16) | (ps << 8) | (self.source as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn msg_with_len(n: usize) -> N2kMessage {
        N2kMessage {
            priority: 3,
            pgn: 126996,
            destination: 0xFF,
            source: 20,
            data: (0..n).map(|i| (i % 256) as u8).collect(),
        }
    }

    #[test]
    fn single_frame_unchanged() {
        let m = msg_with_len(8);
        let frames = m.to_frames(2);
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0].pgn, 126996);
        assert_eq!(frames[0].data, m.data);
    }

    #[test]
    fn fast_packet_framing() {
        // 20 octets → 1 trame BAM (60416) + ceil((20-2)/7) = 3 trames données (60160)
        let m = msg_with_len(20);
        let frames = m.to_frames(3);
        assert_eq!(frames.len(), 4);
        // Première trame : 60416
        assert_eq!(frames[0].pgn, PGN_TP_CM);
        assert_eq!(frames[0].data[0], 3 << 5); // contrôle = séquence 3, compteur 0
        // Taille totale = 3 + 20 = 23 (0x0017) en petit-boutiste
        assert_eq!(frames[0].data[1], 23);
        assert_eq!(frames[0].data[2], 0);
        // PGN 126996 (0x01F014) en petit-boutiste
        assert_eq!(&frames[0].data[3..6], &[0x14, 0xF0, 0x01]);
        // 2 premiers octets de données
        assert_eq!(&frames[0].data[6..8], &[0x00, 0x01]);
        // Trames suivantes : 60160, compteur 1,2,3
        assert_eq!(frames[1].pgn, PGN_TP_DT);
        assert_eq!(frames[1].data[0], (3 << 5) | 1);
        assert_eq!(frames[2].data[0], (3 << 5) | 2);
        assert_eq!(frames[3].data[0], (3 << 5) | 3);
        // Reconstruire les données
        let mut data = vec![frames[0].data[6], frames[0].data[7]];
        for f in &frames[1..] {
            data.extend_from_slice(&f.data[1..]);
        }
        data.truncate(20);
        assert_eq!(data, m.data);
    }
}
