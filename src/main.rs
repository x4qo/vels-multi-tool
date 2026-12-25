#![windows_subsystem = "windows"]

#[path = "core/mod.rs"]
mod engine;
mod ui;

fn main() {
    ui::win::run();
}
