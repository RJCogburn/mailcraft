// SPDX-FileCopyrightText: MailCraft contributors
// SPDX-License-Identifier: MIT OR Apache-2.0
//! One theme all the time, or a pair that changes with the system: which is in use, and that the
//! page says so (#1203).

use egui::Theme;
use egui::accesskit::{Role, Toggled};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use mailcraft_engine::Session;
use serde_json::{Value, json};

use super::follow::{Pair, Pick, following};
use super::in_use;
use crate::theme::{Appearance, Tokens};
use crate::{MailApp, Services, UiState};

const NOW: i64 = 1_791_993_600;
const BOX: &str = "Follow the system's light or dark setting";
type Window = Harness<'static, MailApp>;

fn app() -> MailApp {
    let mut a = MailApp::new(Session::at(mailcraft_engine::sample::mailbox(NOW, 0), NOW, 0), Services::default());
    a.autosave = false;
    a
}

fn own(name: &str, base: &str) -> Value {
    json!({"theme": {"mailcraftTheme": 1, "name": name, "base": base, "colors": {"accent": "#777777"}}})
}

/// File › Options, on a system that is `system`.
fn page(mut app: MailApp, system: Theme) -> Window {
    app.execute("ui.backstage", json!({"page": "options"})).unwrap();
    let mut h = Harness::builder().with_accessibility_check(false).allow_missing_glyphs().with_size(egui::vec2(1280.0, 1300.0)).build_ui_state(
        |ui, app: &mut MailApp| {
            let ctx = ui.ctx().clone();
            app.logic(&ctx);
            app.ui(ui);
        },
        app,
    );
    turn_system(&mut h, system);
    h
}

fn turn_system(h: &mut Window, system: Theme) {
    h.input_mut().system_theme = Some(system);
    h.run_steps(6);
}

fn press(h: &mut Window, role: Role, label: &str) {
    h.get_by_role_and_label(role, label).click();
    h.run_steps(6);
}

fn using(h: &Window) -> Option<String> {
    in_use(&h.state().ui).map(|t| t.name().to_string())
}

fn says(h: &Window, text: &str) -> bool {
    h.query_by_label(text).is_some()
}

/// The cards ticked, by name.
fn chosen(h: &Window) -> Vec<String> {
    let cards = ["Light", "Classic Light", "Dark", "Warm Light", "Slate", "Parchment", "Harbour", "Forest", "Desert", "Ocean", "Use system setting"];
    let ticked = |name: &&str| h.query_all_by_role_and_label(Role::RadioButton, name).any(|n| n.accesskit_node().toggled() == Some(Toggled::True));
    cards.into_iter().filter(ticked).map(str::to_string).collect()
}

#[test]
fn a_theme_for_each_setting_changes_with_the_system() {
    let mut h = page(app(), Theme::Light);
    assert_eq!(chosen(&h), ["Light", "Dark"], "a new installation follows the system, with the plain looks");
    press(&mut h, Role::RadioButton, "Parchment");
    press(&mut h, Role::RadioButton, "Slate");
    assert_eq!(chosen(&h), ["Slate", "Parchment"]);
    assert_eq!(using(&h).as_deref(), Some("Parchment"));
    assert!(says(&h, "Your system is light now, so MailCraft uses Parchment."));
    assert!(!Tokens::get(&h.ctx).dark);
    turn_system(&mut h, Theme::Dark);
    assert_eq!(using(&h).as_deref(), Some("Slate"));
    assert!(says(&h, "Your system is dark now, so MailCraft uses Slate."));
    assert!(Tokens::get(&h.ctx).dark);
    press(&mut h, Role::RadioButton, "Classic Light");
    turn_system(&mut h, Theme::Light);
    assert!(says(&h, "Your system is light now, so MailCraft uses Classic Light."));
    assert_eq!(Tokens::get(&h.ctx).canvas, Tokens::build_classic(h.state().ui.accent, None, false).canvas);
}

#[test]
fn one_theme_stays_whatever_the_system_does() {
    let mut a = app();
    a.execute("ui.useTheme", json!({"name": "Slate"})).unwrap();
    let mut h = page(a, Theme::Dark);
    for system in [Theme::Light, Theme::Dark] {
        turn_system(&mut h, system);
        assert_eq!((chosen(&h), using(&h).as_deref()), (vec!["Slate".to_string()], Some("Slate")));
        assert!(says(&h, "MailCraft always uses Slate, whether your system is light or dark."));
        assert!(Tokens::get(&h.ctx).dark);
    }
}

/// Ticked, what is shown goes to its own side; unticked, what is shown stays. Nothing else.
#[test]
fn the_box_loses_no_choice() {
    let mut a = app();
    a.execute("ui.theme", json!({"value": "system", "light": {"theme": "Desert"}})).unwrap();
    a.execute("ui.useTheme", json!({"name": "Slate"})).unwrap();
    let mut h = page(a, Theme::Dark);
    press(&mut h, Role::CheckBox, BOX);
    assert_eq!((following(&h.state().ui), using(&h).as_deref()), (true, Some("Slate")));
    assert_eq!(chosen(&h), ["Slate", "Desert"]);
    turn_system(&mut h, Theme::Light);
    press(&mut h, Role::CheckBox, BOX);
    assert_eq!((following(&h.state().ui), using(&h).as_deref()), (false, Some("Desert")));
    turn_system(&mut h, Theme::Dark);
    assert_eq!((chosen(&h), using(&h).as_deref()), (vec!["Desert".to_string()], Some("Desert")));
    // The plain looks, the same.
    for (look, system) in [("classicLight", Theme::Light), ("light", Theme::Light), ("dark", Theme::Dark)] {
        h.state_mut().execute("ui.theme", json!({"value": look})).unwrap();
        turn_system(&mut h, system);
        let before = Tokens::get(&h.ctx).canvas;
        press(&mut h, Role::CheckBox, BOX);
        assert!(following(&h.state().ui) && Tokens::get(&h.ctx).canvas == before, "{look} ticked");
        press(&mut h, Role::CheckBox, BOX);
        assert!(h.state().ui.theme == Appearance::from_code(look).unwrap() && Tokens::get(&h.ctx).canvas == before, "{look} unticked");
    }
}

/// A single theme chosen elsewhere (the ribbon, a script, an agent) ends the following, and the
/// page shows it; `system` begins it again with the pair as it was.
#[test]
fn a_single_theme_unticks_the_box() {
    let mut a = app();
    a.execute("ui.theme", json!({"value": "system", "dark": {"theme": "ocean"}})).unwrap();
    let mut h = page(a, Theme::Dark);
    assert_eq!(using(&h).as_deref(), Some("Ocean"));
    let ticked = |h: &Window| h.get_by_role_and_label(Role::CheckBox, BOX).accesskit_node().toggled() == Some(Toggled::True);
    assert!(ticked(&h));
    h.state_mut().execute("ui.useTheme", json!({"name": "Harbour"})).unwrap();
    h.run_steps(4);
    assert!(!ticked(&h) && chosen(&h) == ["Harbour"]);
    h.state_mut().execute("ui.theme", json!({"value": "system"})).unwrap();
    h.run_steps(4);
    assert!(ticked(&h) && using(&h).as_deref() == Some("Ocean"));
}

#[test]
fn a_side_takes_only_what_suits_it() {
    let mut a = app();
    a.execute("ui.importTheme", own("Dark", "light")).unwrap();
    a.execute("ui.useTheme", json!({"name": "Slate"})).unwrap();
    let before = serde_json::to_value(&a.ui).unwrap();
    for junk in [
        json!({"value": "system", "light": {"theme": "Slate"}}),
        json!({"value": "system", "dark": {"theme": "Dark"}}),
        json!({"value": "system", "dark": "light"}),
        json!({"value": "system", "light": "Parchment"}),
        json!({"value": "system", "light": {"theme": "Desert"}, "dark": {"theme": "gone"}}),
        json!({"value": "system", "light": 7}),
        json!({"value": "light", "dark": "dark"}),
    ] {
        assert!(a.execute("ui.theme", junk.clone()).is_err(), "{junk}");
        assert_eq!(serde_json::to_value(&a.ui).unwrap(), before, "{junk}");
    }
    // A theme of the owner's called Dark is a theme, not the plain look.
    a.execute("ui.theme", json!({"value": "system", "light": {"theme": "dark"}, "dark": "dark"})).unwrap();
    assert_eq!(a.ui.follow, Pair { light: Pick::Theme("Dark".into()), dark: Pick::Plain });
    let said = a.execute("ui.themes", json!({})).unwrap();
    assert_eq!((&said["followsSystem"], &said["light"], &said["dark"]), (&json!(true), &json!({"theme": "Dark"}), &json!("dark")));
}

#[test]
fn a_theme_that_goes_or_changes_sides_leaves_the_plain_look() {
    let mut a = app();
    a.ui.system_dark = true;
    a.execute("ui.importTheme", own("Mine", "dark")).unwrap();
    let pair = json!({"value": "system", "dark": {"theme": "Mine"}});
    a.execute("ui.theme", pair.clone()).unwrap();
    // Replaced by a light one of that name.
    a.execute("ui.importTheme", own("Mine", "light")).unwrap();
    a.execute("ui.theme", json!({"value": "system"})).unwrap();
    assert!(following(&a.ui) && in_use(&a.ui).is_none());
    a.execute("ui.importTheme", own("Mine", "dark")).unwrap();
    a.execute("ui.theme", pair).unwrap();
    a.execute("ui.removeTheme", json!({"name": "mine"})).unwrap();
    assert_eq!((following(&a.ui), &a.ui.follow.dark), (true, &Pick::Plain));
}

#[test]
fn a_theme_made_while_following_goes_to_its_own_side() {
    let mut h = page(app(), Theme::Light);
    press(&mut h, Role::Button, "Create Theme…");
    h.get_by_role_and_label(Role::TextInput, "Name").focus();
    h.run_steps(2);
    h.event(egui::Event::Text("Night".into()));
    h.run_steps(4);
    press(&mut h, Role::Button, "Create Theme");
    let ui = &h.state().ui;
    assert_eq!((following(ui), &ui.follow.dark, using(&h)), (true, &Pick::Theme("Night".into()), None));
    assert_eq!(h.state().status_msg.as_ref().map(|s| s.0.as_str()), Some("Night is used when your system is dark."));
    turn_system(&mut h, Theme::Dark);
    assert_eq!(using(&h).as_deref(), Some("Night"));
}

#[test]
fn the_pair_is_saved_and_a_damaged_one_costs_nothing_else() {
    let mut a = app();
    a.execute("ui.theme", json!({"value": "system", "light": "classicLight", "dark": {"theme": "Forest"}})).unwrap();
    let saved = serde_json::to_value(&a.ui).unwrap();
    assert_eq!(saved["systemThemes"], json!({"light": "classicLight", "dark": {"theme": "Forest"}}));
    assert!(saved.get("systemDark").is_none());
    assert_eq!(serde_json::from_value::<UiState>(saved).unwrap().follow, a.ui.follow);
    for bad in [json!(7), json!(null), json!([]), json!({"light": 7, "dark": {"theme": []}}), json!({"dark": "light"})] {
        let ui: UiState = serde_json::from_value(json!({"systemThemes": bad, "accent": "teal"})).unwrap();
        assert_eq!((ui.follow, ui.accent), (Pair::default(), crate::theme::Accent::Teal), "{bad}");
    }
    // Settings from before: following, with the plain looks.
    let old: UiState = serde_json::from_value(json!({"theme": "system"})).unwrap();
    assert!(following(&old) && in_use(&old).is_none());
}
