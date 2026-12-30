//! Interface graphique et logique de simulation.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, RichText};

use crate::model::{self, PgnSetting, SimConfig, Variation, VariationMode, CONFIG_PATH};
use crate::n2k::field::{FieldKind, FieldValue};
use crate::n2k::message::N2kMessage;
use crate::n2k::pgn;
use crate::n2k::pgn::PgnDef;
use crate::sim::SimState;
use crate::transport::{self, TransportEvent, TransportHandle};

const COLOR_TX: Color32 = Color32::from_rgb(120, 180, 255);
const COLOR_RX: Color32 = Color32::from_rgb(150, 220, 150);
const COLOR_ERR: Color32 = Color32::from_rgb(255, 130, 130);
const COLOR_INFO: Color32 = Color32::from_rgb(170, 170, 170);

struct LogEntry {
    color: Color32,
    text: String,
}

pub struct App {
    config: SimConfig,
    transport: Option<TransportHandle>,
    events_rx: Option<mpsc::Receiver<TransportEvent>>,
    log: Vec<LogEntry>,
    selected: usize,
    last_send: HashMap<usize, Instant>,
    add_selection: usize,
    ports: Vec<String>,
    ports_refresh: Instant,
    status: String,
    sim: SimState,
    /// Capture d'écran automatique (variable d'env. SIMU_N2K_SCREENSHOT).
    screenshot: Option<ScreenshotJob>,
}

struct ScreenshotJob {
    path: PathBuf,
    requested: bool,
    start: Instant,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        cc.egui_ctx.set_visuals(egui::Visuals::dark());
        let config = model::SimConfig::load(CONFIG_PATH).unwrap_or_else(|_| {
            let c = SimConfig::default();
            let _ = c.save(CONFIG_PATH);
            c
        });
        let selected = 0usize;
        let screenshot = std::env::var("SIMU_N2K_SCREENSHOT").ok().map(|p| ScreenshotJob {
            path: PathBuf::from(p),
            requested: false,
            start: Instant::now(),
        });
        let mut app = Self {
            config,
            transport: None,
            events_rx: None,
            log: Vec::new(),
            selected,
            last_send: HashMap::new(),
            add_selection: 0,
            ports: Vec::new(),
            ports_refresh: Instant::now() - Duration::from_secs(2),
            status: "Déconnecté".to_string(),
            sim: SimState::new(),
            screenshot,
        };
        app.log_info(format!(
            "Configuration : {} ({} PGN). Mode {}.",
            CONFIG_PATH,
            app.config.pgns.len(),
            if app.config.mode == "loopback" { "boucle locale" } else { "Actisense" }
        ));
        app
    }

    // -- journaux -----------------------------------------------------------
    fn log(&mut self, color: Color32, text: String) {
        self.log.push(LogEntry { color, text });
        if self.log.len() > 2000 {
            self.log.remove(0);
        }
    }
    fn log_tx(&mut self, msg: &N2kMessage) {
        let fp = if msg.is_fast_packet() {
            format!(" [fast-packet, {} trames]", msg.frame_count())
        } else {
            String::new()
        };
        self.log(
            COLOR_TX,
            format!(
                "TX  PGN {} (id 0x{:08X}){}  {}",
                msg.pgn,
                msg.can_id(),
                fp,
                hex_preview(&msg.data)
            ),
        );
    }
    fn log_rx(&mut self, msg: &N2kMessage) {
        let detail = match pgn::def(msg.pgn) {
            Some(d) => format_debug_values(d, &pgn::decode(d, &msg.data)),
            None => String::new(),
        };
        let line = format!("RX  PGN {} (src {})  {}{}", msg.pgn, msg.source, hex_preview(&msg.data), detail);
        self.log(COLOR_RX, line);
    }
    fn log_info(&mut self, text: String) {
        self.log(COLOR_INFO, text);
    }
    fn log_err(&mut self, text: String) {
        self.log(COLOR_ERR, text);
    }

    // -- transport ----------------------------------------------------------
    fn connect(&mut self) {
        self.disconnect();
        let mut th: TransportHandle = if self.config.mode == "loopback" {
            TransportHandle::Loopback(transport::loopback::LoopbackTransport::new())
        } else {
            if self.config.port_name.is_empty() {
                self.status = "Sélectionnez un port série".to_string();
                self.log_err("Aucun port série sélectionné.".to_string());
                return;
            }
            TransportHandle::Actisense(transport::actisense::ActisenseTransport::new(
                self.config.port_name.clone(),
                self.config.baud_rate,
            ))
        };
        match th.connect() {
            Ok(rx) => {
                self.status = format!("Connecté : {}", th.name());
                self.log_info(format!("Connecté ({})", th.name()));
                self.events_rx = Some(rx);
                self.transport = Some(th);
                self.last_send.clear();
                self.sim.reset();
            }
            Err(e) => {
                self.status = "Échec de connexion".to_string();
                self.log_err(format!("Connexion impossible : {e}"));
            }
        }
    }

    fn disconnect(&mut self) {
        if let Some(mut th) = self.transport.take() {
            th.disconnect();
            self.log_info("Déconnecté.".to_string());
        }
        self.events_rx = None;
        if self.status.starts_with("Connecté") || self.status == "Échec de connexion" {
            self.status = "Déconnecté".to_string();
        }
    }

    fn drain_events(&mut self) {
        let mut evs = Vec::new();
        if let Some(rx) = &self.events_rx {
            while let Ok(ev) = rx.try_recv() {
                evs.push(ev);
                if evs.len() > 500 {
                    break;
                }
            }
        }
        for ev in evs {
            match ev {
                TransportEvent::N2kReceived(m) => self.log_rx(&m),
                TransportEvent::Info(s) => self.log_info(s),
                TransportEvent::Error(s) => {
                    self.status = format!("Erreur : {s}");
                    self.log_err(s);
                }
            }
        }
    }

    fn send_pgn(&mut self, idx: usize) {
        let Some(ps) = self.config.pgns.get(idx).cloned() else { return };
        match ps.build_message(&mut self.sim) {
            Ok(msg) => {
                let res = match self.transport.as_mut() {
                    Some(th) => th.send(&msg),
                    None => Err("Aucun transport connecté".to_string()),
                };
                match res {
                    Ok(()) => self.log_tx(&msg),
                    Err(e) => self.log_err(e),
                }
            }
            Err(e) => self.log_err(e),
        }
    }

    /// Émission périodique des PGN activés.
    fn tick_transmit(&mut self) {
        if !self.config.transmit_enabled || self.transport.is_none() {
            return;
        }
        let now = Instant::now();
        let mut jobs: Vec<(usize, N2kMessage)> = Vec::new();
        for (i, ps) in self.config.pgns.iter().enumerate() {
            if !ps.enabled {
                continue;
            }
            let iv = ps.interval_ms.clamp(20, 3_600_000);
            let due = self
                .last_send
                .get(&i)
                .map_or(true, |t| now.duration_since(*t).as_millis() as u64 >= iv);
            if due {
                if let Ok(m) = ps.build_message(&mut self.sim) {
                    jobs.push((i, m));
                }
            }
        }
        for (i, m) in jobs {
            let res = self.transport.as_mut().map(|th| th.send(&m));
            match res {
                Some(Ok(())) => {
                    self.last_send.insert(i, now);
                    self.log_tx(&m);
                }
                Some(Err(e)) => self.log_err(e),
                None => {}
            }
        }
    }

    fn refresh_ports(&mut self) {
        if self.ports_refresh.elapsed() < Duration::from_secs(1) {
            return;
        }
        self.ports_refresh = Instant::now();
        if let Ok(list) = serialport::available_ports() {
            self.ports = list.into_iter().map(|p| p.port_name).collect();
        }
    }

    // -- interface ----------------------------------------------------------
    fn toolbar(&mut self, parent: &mut egui::Ui) {
        egui::Panel::top("toolbar").show(parent, |ui| {
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Mode").strong());
                egui::ComboBox::from_id_salt("mode")
                    .selected_text(if self.config.mode == "loopback" { "Boucle locale (test)" } else { "Actisense NGX-1" })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.config.mode, "loopback".to_string(), "Boucle locale (test)");
                        ui.selectable_value(&mut self.config.mode, "actisense".to_string(), "Actisense NGX-1 (série)");
                    });

                if self.config.mode != "loopback" {
                    self.refresh_ports();
                    ui.separator();
                    ui.label("Port");
                    let port = &mut self.config.port_name;
                    egui::ComboBox::from_id_salt("port")
                        .selected_text(if port.is_empty() { "—".to_string() } else { port.clone() })
                        .width(120.0)
                        .show_ui(ui, |ui| {
                            if self.ports.is_empty() {
                                ui.label("Aucun port détecté");
                            }
                            for p in &self.ports {
                                ui.selectable_value(port, p.clone(), p.as_str());
                            }
                        });
                    ui.label("Débit");
                    egui::ComboBox::from_id_salt("baud")
                        .selected_text(self.config.baud_rate.to_string())
                        .show_ui(ui, |ui| {
                            for b in [115_200u32, 230_400, 57_600] {
                                ui.selectable_value(&mut self.config.baud_rate, b, b.to_string());
                            }
                        });
                }

                ui.separator();
                let connected = self.transport.is_some();
                if connected {
                    if ui.button("Déconnecter").clicked() {
                        self.disconnect();
                    }
                } else if ui.button("Connecter").clicked() {
                    self.connect();
                }

                ui.label(RichText::new(&self.status).color(if connected { COLOR_RX } else { COLOR_INFO }));

                ui.separator();
                ui.label(RichText::new("Émission").strong());
                let mut te = self.config.transmit_enabled;
                if ui.checkbox(&mut te, "périodique").changed() {
                    self.config.transmit_enabled = te;
                    if te {
                        self.last_send.clear();
                        self.sim.reset();
                    }
                }
            });

            ui.horizontal_wrapped(|ui| {
                egui::ComboBox::from_id_salt("add_pgn")
                    .selected_text(self.add_selection_label())
                    .width(320.0)
                    .show_ui(ui, |ui| {
                        for (i, d) in pgn::all_defs().iter().enumerate() {
                            ui.selectable_value(&mut self.add_selection, i, format!("{} — {}", d.pgn, d.name));
                        }
                        ui.selectable_value(&mut self.add_selection, pgn::all_defs().len(), "Personnalisé (raw 8 octets)");
                    });
                if ui.button("Ajouter").clicked() {
                    let src = self.config.default_source;
                    let ps = if self.add_selection < pgn::all_defs().len() {
                        PgnSetting::from_def(&pgn::all_defs()[self.add_selection], src)
                    } else {
                        PgnSetting::custom_pgn(src)
                    };
                    let idx = self.config.pgns.len();
                    self.config.pgns.push(ps);
                    self.selected = idx;
                }
                ui.separator();
                if ui.button("Envoyer tout maintenant").clicked() {
                    let n = self.config.pgns.len();
                    for i in 0..n {
                        self.send_pgn(i);
                    }
                }
                if ui.button("Sauvegarder").clicked() {
                    match self.config.save(CONFIG_PATH) {
                        Ok(()) => self.log_info(format!("Config sauvegardée dans {CONFIG_PATH}")),
                        Err(e) => self.log_err(format!("Sauvegarde impossible : {e}")),
                    }
                }
                if ui.button("Recharger").clicked() {
                    match model::SimConfig::load(CONFIG_PATH) {
                        Ok(c) => {
                            self.config = c;
                            self.selected = 0;
                            self.log_info("Configuration rechargée.".to_string());
                        }
                        Err(e) => self.log_err(format!("Chargement impossible : {e}")),
                    }
                }
            });
            ui.add_space(4.0);
        });
    }

    fn add_selection_label(&self) -> String {
        if self.add_selection < pgn::all_defs().len() {
            let d = &pgn::all_defs()[self.add_selection];
            format!("{} — {}", d.pgn, d.name)
        } else {
            "Personnalisé (raw 8 octets)".to_string()
        }
    }

    fn pgn_list(&mut self, parent: &mut egui::Ui) {
        egui::Panel::left("pgn_list")
            .default_size(270.0)
            .show(parent, |ui| {
                ui.add_space(4.0);
                ui.heading("PGNs configurés");
                ui.add_space(4.0);
                let mut new_sel = self.selected;
                let mut remove: Option<usize> = None;
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    let n = self.config.pgns.len();
                    for i in 0..n {
                        let ps = &self.config.pgns[i];
                        let text = if ps.enabled {
                            ps.label()
                        } else {
                            format!("◻ {}", ps.label())
                        };
                        ui.horizontal(|ui| {
                            if ui.selectable_label(i == new_sel, text).clicked() {
                                new_sel = i;
                            }
                            if ui.small_button("✕").on_hover_text("Supprimer").clicked() {
                                remove = Some(i);
                            }
                        });
                    }
                });
                if let Some(i) = remove {
                    self.config.pgns.remove(i);
                }
                self.selected = new_sel.min(self.config.pgns.len().saturating_sub(1));
            });
    }

    fn editor(&mut self, parent: &mut egui::Ui) {
        if self.config.pgns.is_empty() {
            egui::CentralPanel::default_margins().show(parent, |ui| {
                ui.centered_and_justified(|ui| {
                    ui.label("Aucun PGN configuré. Utilisez « Ajouter » en haut.");
                });
            });
            return;
        }
        if self.selected >= self.config.pgns.len() {
            self.selected = 0;
        }
        let idx = self.selected;
        let mut ps = self.config.pgns[idx].clone();
        let mut send_now = false;

        egui::CentralPanel::default_margins().show(parent, |ui| {
            render_pgn_editor(ui, &mut ps, &mut send_now, &mut self.sim);
        });

        self.config.pgns[idx] = ps;
        if send_now {
            self.send_pgn(idx);
        }
    }

    fn log_panel(&mut self, parent: &mut egui::Ui) {
        egui::Panel::bottom("log")
            .resizable(true)
            .default_size(180.0)
            .show(parent, |ui| {
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    ui.heading("Journal");
                    if ui.button("Effacer").clicked() {
                        self.log.clear();
                    }
                });
                egui::ScrollArea::vertical()
                    .stick_to_bottom(true)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for e in &self.log {
                            ui.label(RichText::new(&e.text).monospace().color(e.color));
                        }
                    });
            });
    }
}

impl App {
    /// Capture d'écran automatique si `SIMU_N2K_SCREENSHOT=<chemin.png>` est défini :
    /// attend 1,2 s (interface stabilisée), capture le framebuffer via egui, écrit le PNG
    /// et quitte. Utile pour régénérer l'image du README sans interaction.
    fn maybe_screenshot(&mut self, ctx: &egui::Context) {
        let Some(job) = &mut self.screenshot else { return };
        if job.requested {
            return;
        }
        if job.start.elapsed() < Duration::from_millis(1200) {
            // l'application ne redessine que sur événement : se réveiller pour la capture
            ctx.request_repaint_after(Duration::from_millis(100));
            return;
        }
        job.requested = true;
        let path = job.path.clone();
        ctx.request_screenshot(move |image| {
            if let Err(e) = save_screenshot(&path, &image) {
                eprintln!("Échec de la capture d'écran vers {} : {e}", path.display());
                std::process::exit(1);
            }
            std::process::exit(0);
        });
        ctx.request_repaint();
    }
}

/// Écrit une `ColorImage` egui en PNG.
fn save_screenshot(path: &std::path::Path, image: &egui::ColorImage) -> Result<(), String> {
    let [w, h] = image.resolution();
    let mut rgba = Vec::with_capacity(w * h * 4);
    for px in image.pixels() {
        rgba.extend_from_slice(&px.to_array());
    }
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
    }
    image::save_buffer(path, &rgba, w as u32, h as u32, image::ColorType::Rgba8)
        .map_err(|e| e.to_string())
}

impl eframe::App for App {
    /// Logique hors affichage : tourne aussi quand la fenêtre est masquée.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.maybe_screenshot(ctx);
        self.drain_events();
        self.tick_transmit();
        if self.transport.is_some() {
            ctx.request_repaint();
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.toolbar(ui);
        self.log_panel(ui);
        self.pgn_list(ui);
        self.editor(ui);
    }
}

// ---------------------------------------------------------------------------
// Édition des champs
// ---------------------------------------------------------------------------

fn render_pgn_editor(
    ui: &mut egui::Ui,
    ps: &mut PgnSetting,
    send_now: &mut bool,
    sim: &mut SimState,
) {
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.heading(ps.label());
            ui.label(
                RichText::new(if ps.enabled { "activé" } else { "désactivé" })
                    .color(if ps.enabled { COLOR_RX } else { COLOR_INFO }),
            );
            if ui.button("Envoyer maintenant").clicked() {
                *send_now = true;
            }
        });

        if let Some(d) = (!ps.custom).then(|| pgn::def(ps.pgn)).flatten() {
            ui.label(RichText::new(d.description).italics().color(COLOR_INFO));
        }
        ui.add_space(6.0);

        ui.horizontal(|ui| {
            ui.checkbox(&mut ps.enabled, "Activer ce PGN");
            ui.add_space(8.0);
            ui.label("Source");
            ui.add(egui::DragValue::new(&mut ps.source).range(0..=252));
            ui.label("Priorité");
            ui.add(egui::DragValue::new(&mut ps.priority).range(0..=7));
            ui.label("Dest.");
            ui.add(egui::DragValue::new(&mut ps.destination).range(0..=255));
            ui.label("Intervalle (ms)");
            ui.add(egui::DragValue::new(&mut ps.interval_ms).range(20..=3_600_000).speed(10));
        });
        ui.add_space(8.0);

        if ps.custom {
            ui.horizontal(|ui| {
                ui.label("PGN");
                ui.add(egui::DragValue::new(&mut ps.pgn).range(0..=262_143).speed(1));
                ui.label("(0 à 262143 = 18 bits)");
            });
            ui.add_space(4.0);
            edit_custom_data(ui, ps);
        } else if let Some(d) = pgn::def(ps.pgn) {
            edit_fields(ui, d, &mut ps.values, &mut ps.variations);
        } else {
            ui.colored_label(COLOR_ERR, "PGN inconnu.");
        }

        ui.add_space(10.0);
        ui.separator();
        ui.label(RichText::new("Aperçu de la trame").strong());
        match ps.build_message(sim) {
            Ok(m) => {
                ui.monospace(format!("CAN ID : 0x{:08X}", m.can_id()));
                if m.is_fast_packet() {
                    ui.monospace(format!(
                        "Fast-packet : {} octets, {} trames CAN",
                        m.data.len(),
                        m.frame_count()
                    ));
                }
                ui.monospace(format!("Données : {}", hex_preview(&m.data)));
                if let Some(d) = pgn::def(m.pgn) {
                    let vals = pgn::decode(d, &m.data);
                    ui.monospace(format_decode(d, &vals));
                }
            }
            Err(e) => {
                ui.colored_label(COLOR_ERR, e);
            }
        }
        ui.add_space(6.0);
    });
}

fn decimals_for(resolution: f64) -> usize {
    if resolution >= 1.0 {
        return 0;
    }
    let d = (-resolution.log10()).ceil() as i32;
    d.clamp(0, 7) as usize
}

fn edit_fields(
    ui: &mut egui::Ui,
    def: &PgnDef,
    values: &mut [FieldValue],
    variations: &mut [Variation],
) {
    let mut vi = 0usize;
    for f in def.fields {
        if f.is_reserved() {
            continue;
        }
        let Some(v) = values.get_mut(vi) else { break };

        ui.horizontal(|ui| {
            ui.label(f.name);
            match f.kind {
                FieldKind::Number { resolution, .. } => {
                    if let FieldValue::Number(n) = v {
                        if f.temperature_celsius {
                            // stocké en kelvin, affiché/saisi en °C
                            let mut c = *n - 273.15;
                            let resp = ui.add(
                                egui::DragValue::new(&mut c).speed(0.5).max_decimals(2),
                            );
                            if resp.changed() {
                                *v = FieldValue::Number(c + 273.15);
                            }
                            ui.label("°C");
                        } else {
                            let step = resolution.clamp(1e-4, 1e4);
                            ui.add(
                                egui::DragValue::new(n)
                                    .speed(step)
                                    .max_decimals(decimals_for(resolution)),
                            );
                            if !f.unit.is_empty() {
                                ui.label(f.unit);
                            }
                        }
                    }
                }
                FieldKind::Lookup { .. } => {
                    if let FieldValue::Lookup(code) = v {
                        let label = f
                            .lookup
                            .iter()
                            .find(|(_, c)| *c == *code)
                            .map(|(n, _)| *n)
                            .unwrap_or("?");
                        egui::ComboBox::from_id_salt(("lookup", f.name))
                            .selected_text(label)
                            .show_ui(ui, |ui| {
                                for (n, c) in f.lookup {
                                    ui.selectable_value(code, *c, *n);
                                }
                            });
                    }
                }
                FieldKind::String { .. } => {
                    if let FieldValue::Text(s) = v {
                        ui.add(egui::TextEdit::singleline(s).desired_width(220.0));
                    }
                }
                FieldKind::Binary { bits } => {
                    if let FieldValue::Raw(bytes) = v {
                        let n = (bits / 8) as usize;
                        if bytes.len() != n {
                            bytes.resize(n, 0);
                        }
                        let mut s = hex_str(bytes);
                        let resp = ui.add(
                            egui::TextEdit::singleline(&mut s)
                                .desired_width(200.0)
                                .font(egui::TextStyle::Monospace),
                        );
                        if resp.changed() {
                            if let Some(parsed) = parse_hex(&s, n) {
                                *bytes = parsed;
                            }
                        }
                    }
                }
                FieldKind::Reserved { .. } | FieldKind::Spare { .. } => unreachable!(),
            }
        });

        // Ligne de variation (champs numériques uniquement).
        if matches!(f.kind, FieldKind::Number { .. }) {
            if let Some(var) = variations.get_mut(vi) {
                ui.horizontal(|ui| {
                    ui.add_space(18.0);
                    ui.label(RichText::new("Var").weak());
                    variation_combo(ui, f.name, var);
                    if var.mode != VariationMode::None {
                        ui.label("Amp");
                        ui.add(egui::DragValue::new(&mut var.amplitude).speed(0.1).max_decimals(4));
                        ui.label("Période (s)");
                        ui.add(
                            egui::DragValue::new(&mut var.period_s)
                                .speed(1.0)
                                .max_decimals(2)
                                .range(0.1..=3600.0),
                        );
                    }
                });
            }
        }

        vi += 1;
    }
}

fn variation_combo(ui: &mut egui::Ui, key: &str, var: &mut Variation) {
    let mut selected = var.mode;
    egui::ComboBox::from_id_salt(("var", key))
        .selected_text(mode_label(&selected))
        .width(110.0)
        .show_ui(ui, |ui| {
            for (label, m) in [
                ("—", VariationMode::None),
                ("Oscillation", VariationMode::Sine),
                ("Bruit", VariationMode::Noise),
                ("Rampe", VariationMode::Sawtooth),
                ("Marche", VariationMode::Walk),
            ] {
                ui.selectable_value(&mut selected, m, label);
            }
        });
    var.mode = selected;
}

fn mode_label(m: &VariationMode) -> &'static str {
    match m {
        VariationMode::None => "—",
        VariationMode::Sine => "Oscillation",
        VariationMode::Noise => "Bruit",
        VariationMode::Sawtooth => "Rampe",
        VariationMode::Walk => "Marche",
    }
}

fn edit_custom_data(ui: &mut egui::Ui, ps: &mut PgnSetting) {
    ui.label("Données brutes (8 octets hexadécimaux, ex. « 00 FF 01 02 03 04 05 06 ») :");
    let mut s = hex_str(&ps.custom_data);
    let resp = ui.add(egui::TextEdit::singleline(&mut s).desired_width(420.0).font(egui::TextStyle::Monospace));
    if resp.changed() {
        if let Some(parsed) = parse_hex(&s, 8) {
            ps.custom_data = parsed.try_into().unwrap_or([0xFF; 8]);
        }
    }
}

fn hex_str(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{:02X}", b)).collect::<Vec<_>>().join(" ")
}

fn parse_hex(s: &str, n: usize) -> Option<Vec<u8>> {
    let clean: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    if clean.len() != n * 2 || !clean.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        out.push(u8::from_str_radix(&clean[2 * i..2 * i + 2], 16).ok()?);
    }
    Some(out)
}

fn format_decode(d: &PgnDef, values: &[FieldValue]) -> String {
    let mut parts = Vec::new();
    let mut vi = 0usize;
    for f in d.fields {
        if f.is_reserved() {
            continue;
        }
        if let Some(v) = values.get(vi) {
            let txt = match v {
                FieldValue::Number(n) => {
                    if f.temperature_celsius {
                        format!("{}={}K ({:.1}°C)", f.name, fmt_num(*n), n - 273.15)
                    } else {
                        format!("{}={}", f.name, fmt_num(*n))
                    }
                }
                FieldValue::Lookup(c) => {
                    let label = f.lookup.iter().find(|(_, x)| *x == *c).map(|(n, _)| *n).unwrap_or("?");
                    format!("{}={}", f.name, label)
                }
                FieldValue::Text(s) => format!("{}={:?}", f.name, s),
                FieldValue::Raw(b) => format!("{}={:02X?}", f.name, b),
            };
            parts.push(txt);
        }
        vi += 1;
    }
    format!("  ·  {}", parts.join("  "))
}

/// Hexadécimal tronqué pour l'affichage des longues trames.
fn hex_preview(data: &[u8]) -> String {
    let s = data.iter().map(|b| format!("{:02X}", b)).collect::<Vec<_>>().join(" ");
    if data.len() > 24 {
        format!("{} … ({} octets)", s.chars().take(71).collect::<String>(), data.len())
    } else {
        s
    }
}

fn fmt_num(n: f64) -> String {
    if n == 0.0 {
        "0".to_string()
    } else if n.abs() >= 1000.0 {
        format!("{:.1}", n)
    } else if n.abs() >= 100.0 {
        format!("{:.2}", n)
    } else if n.abs() >= 1.0 {
        format!("{:.3}", n)
    } else {
        format!("{:.6}", n)
    }
}

fn format_debug_values(d: &PgnDef, values: &[FieldValue]) -> String {
    format_decode(d, values)
}
