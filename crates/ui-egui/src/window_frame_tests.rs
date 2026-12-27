// SPDX-FileCopyrightText: MailCraft contributors
// SPDX-License-Identifier: MIT OR Apache-2.0
//! What each window is told about its frame, as the theme, the system and the option change.

use egui::{SystemTheme, Theme, ViewportCommand, ViewportId};
use mailcraft_engine::Session;
use serde_json::json;

use crate::{MailApp, Services, UiState};

const NOW: i64 = 1_791_993_600;

fn app() -> MailApp {
    let mut a = MailApp::new(Session::at(mailcraft_engine::sample::mailbox(NOW, 0), NOW, 0), Services::default());
    a.autosave = false;
    a
}

/// A pass of `window`, with `open` the windows there are: what it is told about its frame.
fn pass(a: &mut MailApp, ctx: &egui::Context, window: ViewportId, open: &[ViewportId], system: Option<Theme>) -> Vec<SystemTheme> {
    a.logic(ctx);
    let raw = egui::RawInput {
        viewport_id: window,
        viewports: open.iter().map(|id| (*id, egui::ViewportInfo::default())).collect(),
        system_theme: system,
        ..Default::default()
    };
    let mut out = ctx.run_ui(raw, |_| {});
    let commands = out.viewport_output.get_mut(&window).map(|v| std::mem::take(&mut v.commands)).unwrap_or_default();
    out.drop_without_applying_deltas();
    commands
        .into_iter()
        .filter_map(|c| match c {
            ViewportCommand::SetTheme(t) => Some(t),
            _ => None,
        })
        .collect()
}

/// The system's look, as a frame that follows it is told: Windows and macOS follow it themselves.
fn followed(theme: SystemTheme) -> SystemTheme {
    if cfg!(any(target_os = "windows", target_os = "macos")) { SystemTheme::SystemDefault } else { theme }
}

#[test]
fn the_frame_is_mailcrafts_until_the_owner_wants_the_systems() {
    let (mut a, ctx) = (app(), egui::Context::default());
    let root = ViewportId::ROOT;
    let main = |a: &mut MailApp, system| pass(a, &ctx, root, &[root], Some(system));
    a.execute("ui.theme", json!({"value": "light"})).unwrap();
    // (The system's look is known from the first pass on.)
    main(&mut a, Theme::Dark);
    assert!(main(&mut a, Theme::Dark).is_empty(), "told once");
    a.execute("ui.theme", json!({"value": "dark"})).unwrap();
    assert_eq!(main(&mut a, Theme::Dark), [SystemTheme::Dark]);
    a.execute("ui.theme", json!({"value": "light"})).unwrap();
    assert_eq!(main(&mut a, Theme::Dark), [SystemTheme::Light], "MailCraft's look, on a dark system");

    a.execute("ui.systemFrame", json!({"on": true})).unwrap();
    assert_eq!(main(&mut a, Theme::Dark), [followed(SystemTheme::Dark)]);
    assert!(!crate::theme::Tokens::get(&ctx).dark, "what is inside stays light");
    // A theme of colours changes nothing of it.
    a.execute("ui.useTheme", json!({"name": "Warm Light"})).unwrap();
    assert!(main(&mut a, Theme::Dark).is_empty());
    a.execute("ui.systemFrame", json!({"on": false})).unwrap();
    assert_eq!(main(&mut a, Theme::Dark), [SystemTheme::Light], "and back");
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
#[test]
fn a_frame_that_follows_the_system_changes_with_it() {
    let (mut a, ctx) = (app(), egui::Context::default());
    let root = ViewportId::ROOT;
    a.execute("ui.theme", json!({"value": "light"})).unwrap();
    a.execute("ui.systemFrame", json!({"on": true})).unwrap();
    // (`logic` runs before the pass that brings the system's change.)
    let mut settled = |system| [pass(&mut a, &ctx, root, &[root], system), pass(&mut a, &ctx, root, &[root], system)].concat();
    assert_eq!(settled(None), [SystemTheme::SystemDefault], "a desktop that doesn't say");
    assert_eq!(settled(Some(Theme::Dark)), [SystemTheme::Dark]);
    assert_eq!(settled(Some(Theme::Light)), [SystemTheme::Light]);
}

#[test]
fn every_window_is_told_and_one_opened_again_is_told_again() {
    let (mut a, ctx) = (app(), egui::Context::default());
    let (root, message) = (ViewportId::ROOT, ViewportId::from_hash_of("message"));
    let both = [root, message];
    a.execute("ui.theme", json!({"value": "light"})).unwrap();
    pass(&mut a, &ctx, root, &both, Some(Theme::Dark));
    // A window of its own reports a light system on Linux (#266): the main window's counts.
    assert_eq!(pass(&mut a, &ctx, message, &both, Some(Theme::Light)), [SystemTheme::Light]);
    a.execute("ui.systemFrame", json!({"on": true})).unwrap();
    for window in both {
        assert_eq!(pass(&mut a, &ctx, window, &both, Some(Theme::Dark)), [followed(SystemTheme::Dark)]);
    }
    assert!(pass(&mut a, &ctx, message, &both, Some(Theme::Light)).is_empty());
    pass(&mut a, &ctx, root, &[root], Some(Theme::Dark));
    assert_eq!(pass(&mut a, &ctx, message, &both, Some(Theme::Light)), [followed(SystemTheme::Dark)]);
}

#[test]
fn the_choice_is_saved_and_junk_is_refused() {
    let mut a = app();
    assert!(!a.ui.system_frame);
    a.execute("ui.systemFrame", json!({"on": true})).unwrap();
    for junk in [json!({}), json!({"on": "yes"}), json!(null)] {
        assert!(a.execute("ui.systemFrame", junk).is_err());
    }
    let saved = serde_json::to_value(&a.ui).unwrap();
    assert_eq!(saved["systemFrame"], true);
    assert!(serde_json::from_value::<UiState>(saved).unwrap().system_frame);
    assert!(!serde_json::from_value::<UiState>(json!({"systemFrame": 7})).unwrap().system_frame);
}
