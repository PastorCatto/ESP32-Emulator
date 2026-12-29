//! The ESP32 emulator application.

// Do not pop a console window alongside the GUI on Windows release builds,
// but keep it in debug builds where the panic output is worth having.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod dump;
mod hardware;
mod metro;
mod screen;
mod terminal;
mod session;

/// Files named on the command line, classified the same way a drop is.
///
/// Dragging things in is the intended way to use this, but a path argument is
/// what makes the app usable from a shell, a desktop "open with", and a script
/// that wants to reproduce a run.
///
/// Usage: esp32-emulator [firmware.bin] [card.img] [board.toml] [--run] [--bypass]
///                       [--accent RRGGBB] [--meow]
///
/// `--meow` (or just the word `meow`) tells the guest it is running in a VM: the VM-info
/// device answers with its meow bit set, and PURR OS then treats the run as a VM (the wired
/// network driver is planted). Without it the device is ignored, as on a real board.
fn main() -> eframe::Result<()> {
    let mut paths = Vec::new();
    let mut autostart = false;
    let mut bypass = false;
    // The SDK's theme colour, so the emulator can match the rest of the tools.
    let mut accent = std::env::var("ESP32_ACCENT").ok().and_then(|v| metro::parse_accent(&v));
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--accent" => match args.next().as_deref().and_then(metro::parse_accent) {
                Some(colour) => accent = Some(colour),
                None => eprintln!("--accent wants a colour like 1ba1e2"),
            },
            "--run" => autostart = true,
            // "This is a VM": read by the VM-info device when the board is built.
            "--meow" | "meow" => std::env::set_var(devices::vminfo::MEOW_ENV, "1"),
            // What the "Bypass + boot" button does, so a scripted run and a
            // clicked one exercise the same path.
            "--bypass" => {
                bypass = true;
                autostart = true;
            }
            _ => paths.push(std::path::PathBuf::from(arg)),
        }
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([680.0, 580.0])
            .with_min_inner_size([360.0, 300.0])
            .with_title("ESP32 Emulator"),
        ..Default::default()
    };

    eframe::run_native(
        "ESP32 Emulator",
        options,
        Box::new(move |cc| Ok(Box::new(app::App::with_files(cc, &paths, autostart, bypass, accent)))),
    )
}
