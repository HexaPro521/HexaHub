//! Checks with the programs that are really on this computer.

use hexahub::{find, start};
use std::path::Path;

#[test]
#[ignore = "needs the apps on this computer"]
fn finds_the_apps_and_runs_the_ai() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut ai = None;
    for (app, _) in find::APPS {
        let f = find::look(Some(root), app, find::installed(app));
        println!("{} {:?}", app.name, f);
        let p = f.program.unwrap_or_else(|| panic!("no {}", app.name));
        assert!(p.path.is_file());
        assert!(!cfg!(windows) || !p.path.to_string_lossy().contains('/'));
        if app.name == "HexaGrid" {
            let mut c = start::run(&p, None).unwrap();
            std::thread::sleep(std::time::Duration::from_secs(3));
            let runs = c.try_wait().unwrap().is_none();
            c.kill().unwrap();
            assert!(runs, "HexaGrid closed again");
        }
        if app.name == "HexaAI" {
            ai = Some(p);
        }
    }
    let t = std::time::Instant::now();
    println!("{} recent files in {:?}", find::recent(&find::places(), 12).len(), t.elapsed());
    let ai = ai.unwrap();
    let at = start::ai_address(&std::fs::read_to_string(ai.folder.as_ref().unwrap().join("hexa.toml")).unwrap());
    assert!(!start::ai_answers(at), "HexaAI is already running");
    let c = start::ai_run(&ai).unwrap();
    let ok = start::ai_wait(at);
    start::ai_stop(c);
    assert!(ok, "it did not answer");
    assert!(!start::ai_answers(at), "it did not stop");
}
