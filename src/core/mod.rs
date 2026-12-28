pub mod accounts;
pub mod afk;
pub mod arrange;
pub mod builds;
pub mod client;
pub mod discord;
pub mod extras;
pub mod fonts;
pub mod http;
pub mod launch;
pub mod login;
pub mod network;
pub mod oldprefs;
pub mod places;
pub mod playtime;
pub mod proc;
pub mod roblox;
pub mod social;
pub mod startup;
pub mod update;
pub mod util;

use util::bg;

pub fn init() {
    accounts::load();
    places::load();
    arrange::load();
    builds::load();
    client::load();
    fonts::load();
    extras::load();
    playtime::load();
    discord::load();
    afk::load();
    startup::load();
    update::load();
    launch::load_always();
    bg(housekeeping);
    if util::dry() {
        return;
    }
    let _ = std::fs::remove_file(util::with_suffix(&util::self_exe(), ".old"));
    bg(extras::prepare_installs);
    bg(update::startup_check);
    launch::scrub_cookie_file("startup", true);
    launch::hold_mutex();
}

pub fn shutdown() {
    launch::stop_watching();
    launch::release_cookie_lock();
    launch::release_mutex();
    playtime::flush();
}

fn housekeeping() {
    let mut second = 0u64;
    let mut arr = arrange::Watcher::default();
    let mut closer = afk::AutoClose::default();
    loop {
        std::thread::sleep(std::time::Duration::from_secs(1));
        second += 1;
        proc::refresh();
        launch::prune();
        arr.tick();
        arrange::count();
        closer.tick();
        if second % 5 == 0 {
            playtime::tick();
        }
    }
}
