//! Transport en boucle locale : renvoie chaque message émis comme s'il était reçu.
//! Utile pour tester l'encodage sans matériel.

use super::TransportEvent;
use crate::n2k::message::N2kMessage;
use std::sync::mpsc;

pub struct LoopbackTransport {
    tx: Option<mpsc::Sender<TransportEvent>>,
}

impl LoopbackTransport {
    pub fn new() -> Self {
        Self { tx: None }
    }

    pub fn connect(&mut self) -> Result<mpsc::Receiver<TransportEvent>, String> {
        let (tx, rx) = mpsc::channel();
        self.tx = Some(tx);
        Ok(rx)
    }

    pub fn disconnect(&mut self) {
        self.tx = None;
    }

    pub fn send(&mut self, msg: &N2kMessage) -> Result<(), String> {
        if let Some(tx) = &self.tx {
            let _ = tx.send(TransportEvent::N2kReceived(msg.clone()));
        }
        Ok(())
    }
}
