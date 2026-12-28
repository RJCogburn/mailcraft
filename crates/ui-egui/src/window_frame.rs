// SPDX-FileCopyrightText: MailCraft contributors
// SPDX-License-Identifier: MIT OR Apache-2.0
//! Light or dark for the frame that the desktop, or winit on GNOME's Wayland, draws round the
//! windows (#1203): MailCraft's own look, the system's, or always the same, as the owner
//! wants it ([`Look`]).
//!
//! egui does the first by itself (`Options::sync_window_theme`), but not the second, and keeps
//! what it last told each window to itself. So that is off, and [`Frame`] tells every window,
//! the main one and those of messages and appointments, whenever what it should have changes.

use std::collections::HashMap;

use egui::{SystemTheme, Theme, ThemePreference, ViewportCommand, ViewportId};

/// What the frames are light or dark after.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Look {
    /// MailCraft's own theme.
    #[default]
    Theme,
    /// The system's setting, whichever theme MailCraft uses.
    System,
    Light,
    Dark,
}

impl Look {
    /// In picker order.
    pub const ALL: [Look; 4] = [Look::Theme, Look::System, Look::Light, Look::Dark];

    /// The value used in `ui.json` and by the `ui.windowFrame` command.
    pub fn code(self) -> &'static str {
        match self {
            Look::Theme => "theme",
            Look::System => "system",
            Look::Light => "light",
            Look::Dark => "dark",
        }
    }

    pub fn from_code(code: &str) -> Option<Look> {
        Look::ALL.into_iter().find(|l| l.code().eq_ignore_ascii_case(code.trim()))
    }

    /// The English name (translated with `tl!` where shown).
    pub fn label(self) -> &'static str {
        match self {
            Look::Theme => "Match MailCraft's theme",
            Look::System => "Use system setting",
            Look::Light => "Light",
            Look::Dark => "Dark",
        }
    }
}

/// An unknown saved value reads as the default rather than discarding the whole `ui.json`.
impl<'de> serde::Deserialize<'de> for Look {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v = <serde_json::Value as serde::Deserialize>::deserialize(d)?;
        Ok(v.as_str().and_then(Look::from_code).unwrap_or_default())
    }
}

impl serde::Serialize for Look {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.code())
    }
}

/// What the frames should have, and what each window was last told.
struct Frame {
    wanted: SystemTheme,
    told: HashMap<ViewportId, SystemTheme>,
}

impl egui::Plugin for Frame {
    fn debug_name(&self) -> &'static str {
        "window frame"
    }

    fn on_end_pass(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx();
        // (A window that closed is forgotten: one opened again under its name is a new one.)
        ctx.input(|i| self.told.retain(|id, _| i.raw.viewports.contains_key(id)));
        if self.told.insert(ctx.viewport_id(), self.wanted) != Some(self.wanted) {
            ctx.send_viewport_cmd(ViewportCommand::SetTheme(self.wanted));
        }
    }
}

/// The frame `wanted` for a window drawn with `look`. Windows and macOS know the system's best;
/// elsewhere winit doesn't follow the desktop, whose answer is `system`.
fn frame_for(wanted: Look, look: ThemePreference, system: Option<Theme>) -> SystemTheme {
    let look = match (wanted, look) {
        (Look::Light, _) | (Look::Theme, ThemePreference::Light) => Some(Theme::Light),
        (Look::Dark, _) | (Look::Theme, ThemePreference::Dark) => Some(Theme::Dark),
        (Look::System, _) if !cfg!(any(target_os = "windows", target_os = "macos")) => system,
        (Look::System, _) | (Look::Theme, ThemePreference::System) => None,
    };
    match look {
        Some(Theme::Light) => SystemTheme::Light,
        Some(Theme::Dark) => SystemTheme::Dark,
        None => SystemTheme::SystemDefault,
    }
}

/// Take the frames over from egui: once, before the first pass.
pub fn install(ctx: &egui::Context) {
    ctx.options_mut(|o| o.sync_window_theme = false);
    ctx.add_plugin(Frame { wanted: SystemTheme::SystemDefault, told: HashMap::new() });
}

/// Every frame: what the windows' frames should have now.
pub fn follow(ctx: &egui::Context, wanted: Look, look: ThemePreference, system: Option<Theme>) {
    let wanted = frame_for(wanted, look, system);
    let Some(frame) = ctx.plugin_opt::<Frame>() else { return };
    let late: Vec<ViewportId> = {
        let mut frame = frame.lock();
        frame.wanted = wanted;
        frame.told.iter().filter(|(_, told)| **told != wanted).map(|(id, _)| *id).collect()
    };
    // (A window of its own may have nothing else to draw for.)
    for id in late {
        ctx.request_repaint_of(id);
    }
}
