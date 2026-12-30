//! Lecture / écriture de flux de bits NMEA 2000.
//!
//! Convention NMEA 2000 : les champs sont peu-étendus (little-endian) et chaque octet
//! commence par son bit de poids faible (LSB first). Un champ de `n` bits place son bit 0
//! (LSB) au premier bit disponible, son bit `n-1` (MSB) en dernier.

/// Écrit les bits en commençant par le bit de poids faible de chaque valeur.
pub struct BitWriter {
    pub data: Vec<u8>,
    bit_pos: usize,
}

impl BitWriter {
    pub fn new() -> Self {
        Self { data: Vec::new(), bit_pos: 0 }
    }

    /// Écrit les `n` bits de poids faible de `value`, LSB en premier.
    pub fn write_bits(&mut self, value: u64, n: u8) {
        for i in 0..n {
            let bit = (value >> i) & 1;
            let byte_idx = self.bit_pos / 8;
            if self.data.len() <= byte_idx {
                self.data.push(0);
            }
            let bit_idx = self.bit_pos % 8; // LSB du premier octet en premier
            if bit == 1 {
                self.data[byte_idx] |= 1u8 << bit_idx;
            }
            self.bit_pos += 1;
        }
    }

    pub fn write_bytes(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.write_bits(b as u64, 8);
        }
    }
}

/// Lit les bits LSB-first.
pub struct BitReader<'a> {
    data: &'a [u8],
    bit_pos: usize,
}

impl<'a> BitReader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, bit_pos: 0 }
    }

    pub fn read_bits(&mut self, n: u8) -> u64 {
        let mut v = 0u64;
        for i in 0..n {
            let byte = self.data.get(self.bit_pos / 8).copied().unwrap_or(0xFF);
            let bit_idx = self.bit_pos % 8;
            let bit = (byte >> bit_idx) & 1;
            v |= (bit as u64) << i;
            self.bit_pos += 1;
        }
        v
    }

    pub fn read_bytes(&mut self, n: usize) -> Vec<u8> {
        (0..n).map(|_| self.read_bits(8) as u8).collect()
    }
}
