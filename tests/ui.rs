//! Uses the real window off-screen. Pictures are left in target/tmp/shots.

use eframe::egui::{Key, Modifiers, vec2};
use egui_kittest::{Harness, kittest::Queryable};
use hexahub::find::{APPS, Found, Program, Recent};
use hexahub::hub::{Hub, Settings};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

type H = Harness<'static, Hub>;

fn start() -> H {
    let mut h = Harness::builder().with_step_dt(0.05).with_size(vec2(1120.0, 720.0)).wgpu().build_eframe(|cc| {
        let mut hub = Hub::new(&cc.egui_ctx, None);
        hub.settings.motion = Some(false);
        hub.dry = Some(vec![]);
        hub
    });
    // What was really found on this computer arrives first and is then replaced.
    std::thread::sleep(Duration::from_millis(1500));
    h.run_steps(3);
    let hub = h.state_mut();
    for (i, f) in hub.apps.iter_mut().enumerate() {
        let program = Program { path: APPS[i].0.name.into(), folder: None, version: Some((0, i as u32, 0)), installed: i == 1 };
        *f = Found { program: Some(program), setup: (i == 1).then(|| ("setup.exe".into(), (0, 9, 0))), installed: i == 1 };
    }
    hub.apps[APPS.iter().position(|a| a.0.name == "HexaSlides").unwrap()] = Found::default();
    hub.ai_on = true;
    let file = |n: &str, app, h: u64| Recent { path: Path::new("Documents").join(n), app, when: SystemTime::now() - Duration::from_secs(h * 3600) };
    hub.recent = vec![file("Budget.hexagrid", 1, 2), file("Bracket.hexacad", APPS.iter().position(|a| a.0.name == "HexaCAD").unwrap(), 30), file("A very long name that does not fit into a small window at all, really not.hexanotes", 0, 900)];
    h.run_steps(3);
    h
}
fn shot(h: &mut H, name: &str) {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join("shots");
    std::fs::create_dir_all(&d).unwrap();
    h.render().unwrap().save(d.join(format!("{name}.png"))).unwrap();
}
fn done(h: &mut H) -> Vec<(PathBuf, Option<PathBuf>)> {
    std::mem::take(h.state_mut().dry.as_mut().unwrap())
}

#[test]
fn tiles_and_files_start_their_apps() {
    let mut h = start();
    shot(&mut h, "hub");
    h.get_by_label("HexaPhoto").click();
    h.run_steps(3);
    assert_eq!(done(&mut h), [("HexaPhoto".into(), None)]);
    h.get_by_label("Bracket.hexacad").click();
    h.run_steps(3);
    assert_eq!(done(&mut h), [("HexaCAD".into(), Some(Path::new("Documents").join("Bracket.hexacad")))]);
    // One that is not there says so.
    h.get_by_label("HexaSlides").click();
    h.run_steps(3);
    assert!(done(&mut h).is_empty() && h.state().message.is_some());
    shot(&mut h, "missing");
    h.get_by_label("OK").click();
    h.run_steps(3);
    assert!(h.state().message.is_none());
    // The menu of a tile offers the update.
    h.get_by_label("HexaGrid").click_secondary();
    h.run_steps(3);
    h.get_by_label("Update to 0.9.0…");
    shot(&mut h, "menu");
}

#[test]
fn search_and_enter() {
    let mut h = start();
    h.key_press_modifiers(Modifiers::COMMAND, Key::F);
    h.run_steps(2);
    h.event(eframe::egui::Event::Text("vid".into()));
    h.run_steps(2);
    assert!(h.query_by_label("HexaPhoto").is_none());
    h.key_press(Key::Enter);
    h.run_steps(3);
    assert_eq!(done(&mut h), [("HexaVideo".into(), None)]);
    h.state_mut().search = "budget".into();
    h.run_steps(2);
    assert!(h.query_by_label("Budget.hexagrid").is_some() && h.query_by_label("Bracket.hexacad").is_none());
}

#[test]
fn files_find_their_app() {
    let mut h = start();
    let ctx = h.ctx.clone();
    h.state_mut().open(&ctx, "a/x.hexamusic".into());
    h.state_mut().open(&ctx, "a/x.png".into());
    assert_eq!(done(&mut h).iter().map(|d| d.0.to_str().unwrap().to_string()).collect::<Vec<_>>(), ["HexaMusic", "HexaView"]);
    h.state_mut().open(&ctx, "a/old.hexa".into());
    h.run_steps(3);
    shot(&mut h, "choose");
    assert_eq!(h.state().choose.as_ref().unwrap().1.len(), 4);
}

#[test]
fn pinned_files_stay_on_top() {
    let mut h = start();
    h.get_by_label("Bracket.hexacad").click_secondary();
    h.run_steps(3);
    h.get_by_label("Pin to the top").click();
    h.run_steps(3);
    assert_eq!(h.state().settings.pinned, [Path::new("Documents").join("Bracket.hexacad")]);
    let top = |h: &H, n: &str| h.get_by_label(n).rect().top();
    assert!(top(&h, "Bracket.hexacad") < top(&h, "Budget.hexagrid"));
    shot(&mut h, "pinned");
    // Also when it is no longer among the recent ones, but not when it is gone.
    let real = Path::new(env!("CARGO_TARGET_TMPDIR")).join("Old.hexasim");
    std::fs::write(&real, "x").unwrap();
    h.state_mut().settings.pinned = vec![real, "gone.hexagrid".into()];
    h.run_steps(3);
    assert!(h.query_by_label("Old.hexasim").is_some() && h.query_by_label("gone.hexagrid").is_none());
}

#[test]
fn light_and_small() {
    let mut h = start();
    h.state_mut().settings.dark = Some(false);
    h.set_size(vec2(420.0, 560.0));
    h.run_steps(4);
    shot(&mut h, "small-light");
    assert_eq!(Settings::default().dark, Some(true));
}
