//! Couche transport : émission/réception des messages NMEA 2000.

pub mod actisense;
pub mod loopback;

use crate::n2k::message::N2kMessage;
use std::sync::mpsc;

/// Événement remonté à l'interface graphique.
#[derive(Clone, Debug)]
pub enum TransportEvent {
    Info(String),
    Error(String),
    N2kReceived(N2kMessage),
}

/// Transport actif.
pub enum TransportHandle {
    Actisense(actisense::ActisenseTransport),
    Loopback(loopback::LoopbackTransport),
}

impl TransportHandle {
    pub fn name(&self) -> &'static str {
        match self {
            TransportHandle::Actisense(_) => "Actisense NGX-1 (série)",
            TransportHandle::Loopback(_) => "Boucle locale (test)",
        }
    }

    pub fn connect(&mut self) -> Result<mpsc::Receiver<TransportEvent>, String> {
        match self {
            TransportHandle::Actisense(t) => t.connect(),
            TransportHandle::Loopback(t) => t.connect(),
        }
    }

    pub fn disconnect(&mut self) {
        match self {
            TransportHandle::Actisense(t) => t.disconnect(),
            TransportHandle::Loopback(t) => t.disconnect(),
        }
    }

    pub fn send(&mut self, msg: &N2kMessage) -> Result<(), String> {
        match self {
            TransportHandle::Actisense(t) => t.send(msg),
            TransportHandle::Loopback(t) => t.send(msg),
        }
    }
}
