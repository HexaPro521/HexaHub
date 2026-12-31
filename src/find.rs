//! Finds the apps on this computer, and the files made with them.

use hexa_ui::App;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub const APPS: [(&App, &str); 20] = [
    (&hexa_ui::MAIL, "Mail and calendar"),
    (&hexa_ui::WRITE, "Letters and reports"),
    (&hexa_ui::NOTES, "Notes in Markdown"),
    (&hexa_ui::GRID, "Spreadsheets"),
    (&hexa_ui::FORMS, "Forms and quizzes"),
    (&hexa_ui::PDF, "Edit PDF files"),
    (&hexa_ui::SLIDES, "Presentations"),
    (&hexa_ui::TYPES, "Text and code"),
    (&hexa_ui::TOOLS, "Many small tools"),
    (&hexa_ui::MAKER, "Make your own apps"),
    (&hexa_ui::PHOTO, "Edit pictures"),
    (&hexa_ui::VIDEO, "Edit videos"),
    (&hexa_ui::MUSIC, "Make music"),
    (&hexa_ui::CAD, "3D models"),
    (&hexa_ui::SIM, "Play with physics"),
    (&hexa_ui::VIEW, "Look at any file"),
    (&hexa_ui::TV, "Live television"),
    (&hexa_ui::GAMES, "Chess, cards and more"),
    (&hexa_ui::PLAY, "Games with friends"),
    (&hexa_ui::AI, "Your own AI"),
];
pub const AI: usize = 19;

pub type Version = (u32, u32, u32);
pub fn version(t: &str) -> Option<Version> {
    let mut p = t.trim().trim_start_matches('v').split('.').map(|n| n.parse().ok());
    let v = (p.next()??, p.next()??, p.next()??);
    p.next().is_none().then_some(v)
}
pub fn show(v: Version) -> String {
    format!("{}.{}.{}", v.0, v.1, v.2)
}

/// A program that can be started.
#[derive(Clone, Debug, PartialEq)]
pub struct Program {
    pub path: PathBuf,
    /// The folder it works in, if that matters.
    pub folder: Option<PathBuf>,
    pub version: Option<Version>,
    pub installed: bool,
}

/// What is known about one app.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    pub program: Option<Program>,
    /// An installer that would bring something newer than what is installed.
    pub setup: Option<(PathBuf, Version)>,
    /// Whether some version is installed.
    pub installed: bool,
}

/// The folder that holds `Releases`, seen from a program inside of it.
pub fn home(from: &Path) -> Option<PathBuf> {
    from.ancestors().find(|d| d.join("Releases").is_dir()).map(Path::to_path_buf)
}

const CPU: &str = if cfg!(target_pointer_width = "32") { "x86" } else { "x64" };

/// The newest version in the `Releases` folder: the program and its installer.
fn released(root: &Path, app: &App) -> Vec<(Version, PathBuf)> {
    let mut all: Vec<_> = std::fs::read_dir(root.join("Releases").join(app.name))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|d| Some((version(d.file_name().to_str()?)?, d.path())))
        .collect();
    all.sort();
    all.reverse();
    all
}

pub fn look(root: Option<&Path>, app: &App, installed: Option<Program>) -> Found {
    let mut f = Found { installed: installed.is_some(), program: installed.clone(), setup: None };
    let Some(root) = root else { return f };
    if app.name == "HexaAI" {
        // It keeps its settings and models in its own folder, so it has to work there.
        let dir = root.join("HexaAI");
        if dir.join("hexa.toml").is_file() {
            let built = ["target/release/hexa-ai.exe", "dist/HexaAI-portable.exe", "target/release/hexa-ai"].map(|p| p.split('/').fold(dir.clone(), |d, part| d.join(part)));
            let when = |p: &PathBuf| std::fs::metadata(p).and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
            if let Some(path) = built.into_iter().filter(|p| p.is_file()).max_by_key(when) {
                f.program = Some(Program { path, folder: Some(dir), version: None, installed: false });
            }
        }
        return f;
    }
    if !cfg!(windows) {
        return f;
    }
    let now = installed.and_then(|p| p.version);
    for (v, dir) in released(root, app) {
        let file = |end: &str| Some(dir.join(format!("{}-{}-windows-{CPU}{end}.exe", app.name, show(v)))).filter(|p| p.is_file());
        if now.is_none_or(|n| v > n) {
            if f.setup.is_none() {
                f.setup = file("-setup").map(|p| (p, v));
            }
            if let Some(path) = file("") {
                f.program = Some(Program { path, folder: None, version: Some(v), installed: false });
                break;
            }
        }
    }
    f
}

/// The installed version, from the list that Windows keeps.
#[cfg(windows)]
pub fn installed(app: &App) -> Option<Program> {
    use winreg::{RegKey, enums::HKEY_CURRENT_USER};
    let list = RegKey::predef(HKEY_CURRENT_USER).open_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall").ok()?;
    let exe = if app.name == "HexaAI" { "hexa-ai.exe".into() } else { format!("{}.exe", app.name.to_lowercase()) };
    list.enum_keys().flatten().filter_map(|k| list.open_subkey(k).ok()).find_map(|k| {
        let name: String = k.get_value("DisplayName").ok()?;
        if name != app.name && !name.starts_with(&format!("{} ", app.name)) {
            return None;
        }
        let path = PathBuf::from(k.get_value::<String, _>("InstallLocation").ok()?).join(&exe);
        path.is_file().then(|| Program { path, folder: None, version: k.get_value::<String, _>("DisplayVersion").ok().and_then(|v| version(&v)), installed: true })
    })
}
/// Elsewhere, the programs are where all others are too.
#[cfg(not(windows))]
pub fn installed(app: &App) -> Option<Program> {
    let mac = PathBuf::from(format!("/Applications/{0}.app/Contents/MacOS/{1}", app.name, app.name.to_lowercase()));
    let dirs = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect::<Vec<_>>()).unwrap_or_default();
    let all = dirs.into_iter().map(|d| d.join(app.name.to_lowercase())).chain([mac]);
    all.into_iter().find(|p| p.is_file()).map(|path| Program { path, folder: None, version: None, installed: true })
}

/// The apps that an ending belongs to. HexaView takes everything that has no app of its own.
pub fn apps_for(ext: &str) -> Vec<usize> {
    let own: Vec<usize> = (0..APPS.len()).filter(|&i| APPS[i].0.is_own(ext)).collect();
    if own.is_empty() { vec![APPS.iter().position(|a| a.0.name == "HexaView").unwrap()] } else { own }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Recent {
    pub path: PathBuf,
    pub app: usize,
    pub when: SystemTime,
}

/// A single file, if it is still there and one app is right for it.
pub fn one(path: &Path) -> Option<Recent> {
    let when = std::fs::metadata(path).and_then(|m| m.modified()).ok()?;
    let app = *apps_for(&path.extension()?.to_string_lossy()).first()?;
    Some(Recent { path: path.into(), app, when })
}

/// The folders where people keep their files.
pub fn places() -> Vec<PathBuf> {
    let var = |n: &str| std::env::var_os(n).filter(|v| !v.is_empty()).map(PathBuf::from);
    let homes = [var("USERPROFILE").or_else(|| var("HOME")), var("OneDrive")];
    let mut all: Vec<PathBuf> = homes.into_iter().flatten().flat_map(|h| ["Documents", "Desktop", "Downloads", "Pictures", "Music", "Videos"].map(|d| h.join(d))).filter(|d| d.is_dir()).collect();
    all.dedup();
    all
}

/// The files of the apps that were changed last. Only names and dates are read.
pub fn recent(places: &[PathBuf], most: usize) -> Vec<Recent> {
    let mut out: Vec<Recent> = vec![];
    let mut todo: Vec<(PathBuf, u32)> = places.iter().rev().map(|p| (p.clone(), 0)).collect();
    // Enough for a well-filled computer, and an end for a huge one.
    let mut left = 60_000;
    while let Some((dir, depth)) = todo.pop() {
        for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            left -= 1;
            if left == 0 {
                todo.clear();
                break;
            }
            let (Ok(kind), name) = (e.file_type(), e.file_name()) else { continue };
            let name = name.to_string_lossy();
            if kind.is_dir() {
                if depth < 4 && !name.starts_with('.') && !["node_modules", "target"].contains(&&*name) {
                    todo.push((e.path(), depth + 1));
                }
                continue;
            }
            let Some((_, ext)) = name.rsplit_once('.') else { continue };
            let Some(app) = APPS.iter().position(|a| !a.0.ext.is_empty() && ext.eq_ignore_ascii_case(a.0.ext)) else { continue };
            let when = e.metadata().and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
            out.push(Recent { path: e.path(), app, when });
        }
    }
    out.sort_by(|a, b| b.when.cmp(&a.when).then_with(|| a.path.cmp(&b.path)));
    out.dedup_by(|a, b| a.path == b.path);
    out.truncate(most);
    out
}

/// "5 minutes ago"
pub fn ago(t: SystemTime) -> String {
    let s = SystemTime::now().duration_since(t).map_or(0, |d| d.as_secs());
    let (n, unit) = match s {
        0..60 => return "just now".into(),
        60..3600 => (s / 60, "minute"),
        3600..86400 => (s / 3600, "hour"),
        86400..2_592_000 => (s / 86400, "day"),
        2_592_000..31_536_000 => (s / 2_592_000, "month"),
        _ => (s / 31_536_000, "year"),
    };
    format!("{n} {unit}{} ago", if n == 1 { "" } else { "s" })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(root: &Path, file: &str) {
        let p = root.join(file);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, "x").unwrap();
    }
    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("hexahub-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    #[cfg(windows)]
    fn takes_the_newest_version() {
        let d = dir("newest");
        for (v, setup) in [("0.9.0", true), ("0.10.0", true), ("0.11.0", false)] {
            put(&d, &format!("Releases/HexaGrid/{v}/HexaGrid-{v}-windows-{CPU}.exe"));
            if setup {
                put(&d, &format!("Releases/HexaGrid/{v}/HexaGrid-{v}-windows-{CPU}-setup.exe"));
            }
        }
        // Only for another system: the version before is taken.
        put(&d, "Releases/HexaGrid/0.12.0/HexaGrid-0.12.0-web.zip");
        let f = look(Some(&d), &hexa_ui::GRID, None);
        assert_eq!(f.program.unwrap().version, Some((0, 11, 0)));
        let old = |v| Some(Program { path: "x".into(), folder: None, version: Some(v), installed: true });
        let f = look(Some(&d), &hexa_ui::GRID, old((0, 9, 0)));
        assert!(f.installed && !f.program.unwrap().installed);
        // What is installed is kept, if it is as new.
        let f = look(Some(&d), &hexa_ui::GRID, old((0, 11, 0)));
        assert!(f.program.unwrap().installed && f.setup.is_none());
        assert_eq!(look(Some(&d), &hexa_ui::NOTES, None), Found::default());
        assert_eq!(home(&d.join("Releases/HexaGrid/0.9.0/a.exe")), Some(d.clone()));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn the_ai_works_in_its_own_folder() {
        let d = dir("ai");
        put(&d, "HexaAI/target/release/hexa-ai.exe");
        assert_eq!(look(Some(&d), &hexa_ui::AI, None).program, None);
        put(&d, "HexaAI/hexa.toml");
        assert_eq!(look(Some(&d), &hexa_ui::AI, None).program.unwrap().folder, Some(d.join("HexaAI")));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn recent_files_are_those_of_the_apps() {
        let d = dir("recent");
        for f in ["a.hexagrid", "deep/er/b.HEXACAD", "c.txt", ".git/d.hexagrid", "node_modules/e.hexagrid", "hexagrid"] {
            put(&d, f);
        }
        let r = recent(&[d.clone(), d.clone()], 10);
        let mut names: Vec<_> = r.iter().map(|r| (r.path.file_name().unwrap().to_str().unwrap(), APPS[r.app].0.name)).collect();
        names.sort();
        assert_eq!(names, [("a.hexagrid", "HexaGrid"), ("b.HEXACAD", "HexaCAD")]);
        assert_eq!(recent(&[d.clone()], 1).len(), 1);
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn endings_lead_to_their_apps() {
        let names = |e| apps_for(e).iter().map(|&i| APPS[i].0.name).collect::<Vec<_>>();
        assert_eq!(names("hexacad"), ["HexaCAD"]);
        assert_eq!(names("hexa").len(), 4);
        assert_eq!(names("jpg"), ["HexaView"]);
        assert_eq!(version("0.10.2"), Some((0, 10, 2)));
        assert!(version("0.1").is_none() && version("0.1.2.3").is_none() && version("x").is_none());
        assert_eq!(ago(SystemTime::now() - std::time::Duration::from_secs(7300)), "2 hours ago");
    }
}
