// SPDX-FileCopyrightText: MailCraft contributors
// SPDX-License-Identifier: MIT OR Apache-2.0
//! Light or dark for the frame that the desktop, or winit on GNOME's Wayland, draws round the
//! windows (#1203): MailCraft's own look, or the system's when the owner wants that
//! (`UiState::system_frame`).
//!
//! egui does the first by itself (`Options::sync_window_theme`), but not the second, and keeps
//! what it last told each window to itself. So that is off, and [`Frame`] tells every window,
//! the main one and those of messages and appointments, whenever what it should have changes.

use std::collections::HashMap;

use egui::{SystemTheme, Theme, ThemePreference, ViewportCommand, ViewportId};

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

/// The frame for a window drawn with `look`: that, or with `follow` the system's. Windows and
/// macOS know theirs best; elsewhere winit doesn't follow the desktop, whose answer is `system`.
fn frame_for(follow: bool, look: ThemePreference, system: Option<Theme>) -> SystemTheme {
    let look = match look {
        _ if follow && cfg!(any(target_os = "windows", target_os = "macos")) => None,
        _ if follow => system,
        ThemePreference::Light => Some(Theme::Light),
        ThemePreference::Dark => Some(Theme::Dark),
        ThemePreference::System => None,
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
pub fn follow(ctx: &egui::Context, follow: bool, look: ThemePreference, system: Option<Theme>) {
    let wanted = frame_for(follow, look, system);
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
