// No console window behind the app in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
use hexahub::{gpu, hub::Hub, motion};
use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;

fn main() -> eframe::Result {
    motion::detect();
    let view = egui::ViewportBuilder::default()
        .with_inner_size([1120.0, 720.0])
        .with_min_inner_size([420.0, 360.0])
        .with_title("HexaHub")
        .with_app_id("hexahub")
        .with_icon(hexa_ui::window_icon(&hexa_ui::HUB))
        .with_drag_and_drop(true);
    let tries = gpu::attempts();
    // Another graphics system is tried only if the window never came up.
    let started = Rc::new(Cell::new(false));
    let mut result = Ok(());
    for (i, backends) in tries.iter().enumerate() {
        #[allow(unused_mut)]
        let mut options = eframe::NativeOptions { viewport: view.clone(), centered: true, wgpu_options: gpu::config(*backends, i + 1 == tries.len()), ..Default::default() };
        #[cfg(target_os = "macos")]
        {
            use winit::platform::macos::EventLoopBuilderExtMacOS;
            options.event_loop_builder = Some(Box::new(|b| {
                b.with_default_menu(false);
            }));
        }
        let up = started.clone();
        result = eframe::run_native(
            "HexaHub",
            options,
            Box::new(move |cc| {
                up.set(true);
                Ok(Box::new(Hub::new(&cc.egui_ctx, data_dir())))
            }),
        );
        if result.is_ok() || started.get() {
            break;
        }
    }
    if let Err(e) = &result {
        // Release builds have no console, so say it in a window.
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title("HexaHub")
            .set_description(format!("HexaHub cannot draw its window. Updating the graphics driver may help.\n\n{e}"))
            .show();
    }
    result
}

/// Folder for settings.
fn data_dir() -> Option<PathBuf> {
    let var = |n| std::env::var_os(n).filter(|v| !v.is_empty()).map(PathBuf::from);
    let base = if cfg!(windows) {
        var("APPDATA")
    } else if cfg!(target_os = "macos") {
        var("HOME").map(|h| h.join("Library/Application Support"))
    } else {
        var("XDG_CONFIG_HOME").or_else(|| var("HOME").map(|h| h.join(".config")))
    };
    Some(base?.join("HexaHub"))
}
