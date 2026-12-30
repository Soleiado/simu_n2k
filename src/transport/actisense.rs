//! Transport Actisense NGX-1 / NGT-1 (interface USB série).
//!
//! Protocole binaire Actisense « NGT » (utilisé par NGT-1 et NGX-1 en mode Transfer) :
//!
//! ```text
//! <DLE><STX> <command> <len> <data…> <checksum> <DLE><ETX>
//! ```
//!
//! - DLE = 0x10, STX = 0x02, ETX = 0x03
//! - `<command>` : `N2K_MSG_SEND` = 0x94 (host → bus), `N2K_MSG_RECEIVED` = 0x93
//!   (bus → host), `NGT_MSG_SEND` = 0xA1, `NGT_MSG_RECEIVED` = 0xA0
//! - `<len>` : longueur (1 octet) des données non échappées
//! - `<checksum>` : complément à 2 tel que `command + len + data + checksum ≡ 0 (mod 256)`
//! - tout octet 0x10 dans command/len/data/checksum est doublé (DLE stuffing)
//!
//! Message N2K en émission (`N2K_MSG_SEND`) : `[prio] [PGN 3o LE] [dest] [len] [data…]`
//! Message N2K en réception (`N2K_MSG_RECEIVED`) :
//! `[prio] [PGN 3o LE] [dest] [src] [time 4o LE] [len] [data…]`

use super::TransportEvent;
use crate::n2k::message::N2kMessage;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::Duration;

pub const DLE: u8 = 0x10;
pub const STX: u8 = 0x02;
pub const ETX: u8 = 0x03;

pub const N2K_MSG_SEND: u8 = 0x94;
pub const N2K_MSG_RECEIVED: u8 = 0x93;
pub const NGT_MSG_SEND: u8 = 0xA1;
pub const NGT_MSG_RECEIVED: u8 = 0xA0;

/// « Set Operating Mode » → passe la passerelle en « Transfer Receive All »
/// (renvoie tous les PGN reçus sur le bus).
const SET_OPERATING_MODE: [u8; 3] = [0x11, 0x02, 0x00];

pub struct ActisenseTransport {
    port_name: String,
    baud_rate: u32,
    port: Option<Box<dyn serialport::SerialPort>>,
    running: Option<Arc<AtomicBool>>,
    thread: Option<thread::JoinHandle<()>>,
    seq: u8,
}

impl ActisenseTransport {
    pub fn new(port_name: String, baud_rate: u32) -> Self {
        Self { port_name, baud_rate, port: None, running: None, thread: None, seq: 0 }
    }

    pub fn connect(&mut self) -> Result<mpsc::Receiver<TransportEvent>, String> {
        self.disconnect();

        let port = serialport::new(&self.port_name, self.baud_rate)
            .data_bits(serialport::DataBits::Eight)
            .stop_bits(serialport::StopBits::One)
            .parity(serialport::Parity::None)
            .flow_control(serialport::FlowControl::None)
            .timeout(Duration::from_millis(50))
            .open()
            .map_err(|e| format!("Impossible d'ouvrir {} : {}", self.port_name, e))?;

        let mut reader = port.try_clone().map_err(|e| e.to_string())?;
        let (tx, rx) = mpsc::channel();
        let running = Arc::new(AtomicBool::new(true));
        let run_flag = running.clone();
        let tx2 = tx.clone();

        // Passer en mode « Transfer Receive All » (l'NGX-1 revient en mode Convert
        // à chaque mise sous tension).
        {
            let mut p = port.try_clone().map_err(|e| e.to_string())?;
            let frame = encode_frame(NGT_MSG_SEND, &SET_OPERATING_MODE);
            if let Err(e) = p.write_all(&frame) {
                let _ = tx.send(TransportEvent::Info(format!(
                    "Avertissement : impossible d'envoyer SetOperatingMode ({e})"
                )));
            } else {
                let _ = tx.send(TransportEvent::Info(
                    "SetOperatingMode → Transfer Receive All".to_string(),
                ));
            }
        }

        let thread = thread::spawn(move || {
            let mut parser = FrameParser::new();
            let mut buf = [0u8; 512];
            while run_flag.load(Ordering::Relaxed) {
                match reader.read(&mut buf) {
                    Ok(0) => {}
                    Ok(n) => {
                        for &b in &buf[..n] {
                            if let Some(body) = parser.feed(b) {
                                handle_frame(&body, &tx2);
                            }
                        }
                    }
                    Err(ref e) if e.kind() == std::io::ErrorKind::TimedOut => {}
                    Err(e) => {
                        let _ = tx2.send(TransportEvent::Error(format!("Erreur de lecture : {e}")));
                        break;
                    }
                }
            }
        });

        self.port = Some(port);
        self.running = Some(running);
        self.thread = Some(thread);
        Ok(rx)
    }

    pub fn disconnect(&mut self) {
        if let Some(r) = &self.running {
            r.store(false, Ordering::Relaxed);
        }
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
        self.running = None;
        self.port = None;
    }

    pub fn send(&mut self, msg: &N2kMessage) -> Result<(), String> {
        let port = self.port.as_mut().ok_or("Non connecté")?;
        let frames = msg.to_frames(self.seq);
        if msg.is_fast_packet() {
            self.seq = (self.seq + 1) & 0x07;
        }
        for f in &frames {
            let frame = encode_tx(f);
            port.write_all(&frame).map_err(|e| format!("Erreur d'écriture : {e}"))?;
        }
        let _ = port.flush();
        Ok(())
    }
}

/// Encode un message NMEA 2000 en trame binaire NGX/NGT (émission vers le bus).
pub fn encode_tx(msg: &N2kMessage) -> Vec<u8> {
    let mut payload = Vec::with_capacity(6 + msg.data.len());
    payload.push(msg.priority & 0x07);
    payload.push((msg.pgn & 0xFF) as u8);
    payload.push(((msg.pgn >> 8) & 0xFF) as u8);
    payload.push(((msg.pgn >> 16) & 0x03) as u8); // bits DP / EDP uniquement
    payload.push(msg.destination);
    payload.push(msg.data.len() as u8);
    payload.extend_from_slice(&msg.data);
    encode_frame(N2K_MSG_SEND, &payload)
}

/// Encapsule command + données dans une trame binaire (DLE/STX … DLE/ETX).
fn encode_frame(command: u8, data: &[u8]) -> Vec<u8> {
    let mut sum: u8 = command;
    sum = sum.wrapping_add(data.len() as u8);
    for &b in data {
        sum = sum.wrapping_add(b);
    }
    let checksum = sum.wrapping_neg(); // complément à 2

    let mut frame = Vec::with_capacity(data.len() + 7);
    frame.push(DLE);
    frame.push(STX);
    push_stuffed(&mut frame, command);
    push_stuffed(&mut frame, data.len() as u8);
    for &b in data {
        push_stuffed(&mut frame, b);
    }
    push_stuffed(&mut frame, checksum);
    frame.push(DLE);
    frame.push(ETX);
    frame
}

fn push_stuffed(out: &mut Vec<u8>, b: u8) {
    out.push(b);
    if b == DLE {
        out.push(DLE);
    }
}

/// Analyse une trame complète (corps désencadré : command + len + data + checksum).
fn handle_frame(body: &[u8], tx: &mpsc::Sender<TransportEvent>) {
    if body.len() < 3 {
        return;
    }
    let sum = body.iter().fold(0u8, |a, &b| a.wrapping_add(b));
    if sum != 0 {
        let hex = body.iter().map(|b| format!("{:02X}", b)).collect::<Vec<_>>().join(" ");
        let _ = tx.send(TransportEvent::Info(format!(
            "[NGX] trame reçue avec checksum invalide : {hex}"
        )));
        return;
    }

    let command = body[0];
    let len = body[1] as usize;
    let end = 2 + len.min(body.len().saturating_sub(2));
    let data = &body[2..end];

    match command {
        N2K_MSG_RECEIVED => match parse_n2k_received(data) {
            Some(m) => {
                let _ = tx.send(TransportEvent::N2kReceived(m));
            }
            None => {
                let _ = tx.send(TransportEvent::Info(format!(
                    "[NGX] trame N2K invalide : {:02X?}",
                    data
                )));
            }
        },
        NGT_MSG_RECEIVED => {
            let hex = data.iter().map(|b| format!("{:02X}", b)).collect::<Vec<_>>().join(" ");
            let _ = tx.send(TransportEvent::Info(format!("[NGX] statut (0x{:02X}) : {hex}", data[0])));
        }
        _ => {
            let hex = data.iter().map(|b| format!("{:02X}", b)).collect::<Vec<_>>().join(" ");
            let _ = tx.send(TransportEvent::Info(format!("[NGX] opcode 0x{command:02X} : {hex}")));
        }
    }
}

/// Extrait un message NMEA 2000 d'un payload reçu (en-tête 11 octets).
fn parse_n2k_received(payload: &[u8]) -> Option<N2kMessage> {
    if payload.len() < 11 {
        return None;
    }
    let priority = payload[0] & 0x07;
    let pgn = payload[1] as u32 | ((payload[2] as u32) << 8) | ((payload[3] as u32) << 16);
    let destination = payload[4];
    let source = payload[5];
    // timestamp relatif 4 octets (payload[6..10]), ignoré
    let len = payload[10] as usize;
    let avail = payload.len().saturating_sub(11);
    let data = payload[11..11 + len.min(avail)].to_vec();
    Some(N2kMessage { priority, pgn, destination, source, data })
}

/// Machine à états de déframage DLE/STX … DLE/ETX avec DLE stuffing.
struct FrameParser {
    body: Vec<u8>,
    expecting_escape: bool,
    in_message: bool,
}

impl FrameParser {
    fn new() -> Self {
        Self { body: Vec::new(), expecting_escape: false, in_message: false }
    }

    /// Retourne `Some(body)` à chaque trame complète désencadrée.
    fn feed(&mut self, b: u8) -> Option<Vec<u8>> {
        if self.in_message {
            if self.expecting_escape {
                self.expecting_escape = false;
                match b {
                    0x10 => self.body.push(0x10),
                    0x03 => {
                        self.in_message = false;
                        return Some(std::mem::take(&mut self.body));
                    }
                    0x02 => self.body.clear(),
                    _ => {}
                }
            } else if b == 0x10 {
                self.expecting_escape = true;
            } else {
                self.body.push(b);
            }
            None
        } else if self.expecting_escape {
            self.expecting_escape = false;
            if b == 0x02 {
                self.in_message = true;
                self.body.clear();
            }
            None
        } else if b == 0x10 {
            self.expecting_escape = true;
            None
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Déframe en vérifiant DLE/STX … DLE/ETX et en dé-stuffant, retourne le corps (checksum compris).
    fn deframe(frame: &[u8]) -> Vec<u8> {
        assert_eq!(frame[0], DLE);
        assert_eq!(frame[1], STX);
        assert_eq!(frame[frame.len() - 2], DLE);
        assert_eq!(frame[frame.len() - 1], ETX);
        let mut body = Vec::new();
        let mut i = 2;
        while i < frame.len() - 2 {
            body.push(frame[i]);
            if frame[i] == DLE {
                i += 1; // octet de bourrage
            }
            i += 1;
        }
        body
    }

    #[test]
    fn frame_checksum_is_twos_complement() {
        let msg = N2kMessage {
            priority: 2,
            pgn: 129025,
            destination: 0xFF,
            source: 35,
            data: vec![0x00, 0x0B, 0x6B, 0x1B, 0x00, 0xD3, 0xCE, 0xFE],
        };
        let frame = encode_tx(&msg);
        let body = deframe(&frame);
        // command = 0x94, len = 6 + 8 = 14
        assert_eq!(body[0], N2K_MSG_SEND);
        assert_eq!(body[1], 14);
        // checksum = complément à 2 : la somme de tout le corps doit être 0
        let sum = body.iter().fold(0u8, |a, &b| a.wrapping_add(b));
        assert_eq!(sum, 0);
    }

    #[test]
    fn frame_roundtrip() {
        let msg = N2kMessage {
            priority: 2,
            pgn: 129025,
            destination: 0xFF,
            source: 35,
            data: vec![0x00, 0x0B, 0x6B, 0x1B, 0x00, 0xD3, 0xCE, 0xFE],
        };
        let frame = encode_tx(&msg);
        let body = deframe(&frame);
        // corps = [cmd][len][prio][pgn3][dst][datalen][data...]
        assert_eq!(body[2], 2); // priorité
        assert_eq!(body[3], 0x01); // PGN octet bas
        assert_eq!(body[4], 0xF8); // PF
        assert_eq!(body[5], 0x01); // DP/EDP (bit 16 = DP)
        assert_eq!(body[6], 0xFF); // destination
        assert_eq!(body[7], 8); // longueur des données
        assert_eq!(&body[8..16], &msg.data[..]);
    }

    #[test]
    fn dle_stuffing_roundtrip() {
        let msg = N2kMessage {
            priority: 6,
            pgn: 61184,
            destination: 0xFF,
            source: 10,
            data: vec![0x10, 0x10, 0x00, 0x10, 0x10, 0x01, 0x02, 0x03],
        };
        let frame = encode_tx(&msg);
        let body = deframe(&frame);
        assert_eq!(&body[8..16], &msg.data[..]);
    }

    #[test]
    fn parser_recovers_received_message() {
        // Construit une trame de réception (0x93, en-tête 11 octets) et la décode.
        let payload: Vec<u8> = vec![
            2,             // priorité
            0x01, 0xF8, 0x01, // PGN 129025
            0xFF,          // destination
            35,            // source
            0x10, 0x00, 0x00, 0x00, // timestamp 4 octets
            8,             // longueur
            0x00, 0x0B, 0x6B, 0x1B, 0x00, 0xD3, 0xCE, 0xFE, // données
        ];
        let frame = encode_frame(N2K_MSG_RECEIVED, &payload);
        let mut p = FrameParser::new();
        let mut got = None;
        for &b in &frame {
            if let Some(body) = p.feed(b) {
                got = Some(body);
            }
        }
        let body = got.expect("aucune trame extraite");
        assert_eq!(body[0], N2K_MSG_RECEIVED);
        let parsed = parse_n2k_received(&body[2..body.len()]).unwrap();
        assert_eq!(parsed.pgn, 129025);
        assert_eq!(parsed.source, 35);
        assert_eq!(parsed.data.len(), 8);
        assert_eq!(parsed.data[0], 0x00);
    }
}
