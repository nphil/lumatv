//! Plugins: the rail's section that lists every plugin with its state, by the three tabs of the section table. Each row opens the
//! plugin's own page, which is where it is switched on and where its connection page hangs.

use super::sections::tab;
use super::util::go;
use crate::settings::ctx::Ctx;
use crate::settings::page::Page;
use crate::settings::row::Row;

/// A plugin as the list shows it: the page it opens, its name, glyph, the section tab it is under and its state in words.
struct Entry {
    page: &'static str,
    label: &'static str,
    icon: &'static str,
    tab: &'static str,
    state: fn(&Ctx) -> String,
}

fn receiver_state(c: &Ctx) -> String {
    if super::receiver::on(c) { "On" } else { "Off" }.into()
}

const ENTRIES: [Entry; 15] = [
    Entry { page: "homeassistant", label: "Home Assistant", icon: "house-wifi", tab: "Smart home", state: super::homeassistant::words },
    Entry { page: "hadevice", label: "Home Assistant device", icon: "radio", tab: "Smart home", state: super::ha_device::summary },
    Entry { page: "ssgw", label: "Home Assistant gateway", icon: "router", tab: "Smart home", state: super::ssgw::summary },
    Entry { page: "cameras", label: "Cameras", icon: "video", tab: "Smart home", state: super::cameras::summary },
    Entry { page: "receiver", label: "Receiver", icon: "boom-box", tab: "Sound & media", state: receiver_state },
    Entry { page: "audio-passthrough", label: "Dolby TrueHD & Atmos passthrough", icon: "audio-lines", tab: "Sound & media", state: super::audio_passthrough::summary },
    Entry { page: "voice-assistant", label: "Voice assistant", icon: "mic", tab: "Sound & media", state: super::voice_assistant::summary },
    Entry { page: "tuner", label: "Live TV Tuner", icon: "antenna", tab: "Sound & media", state: super::tuner::summary },
    Entry { page: "guidedata", label: "Guide data", icon: "tv-minimal", tab: "Sound & media", state: super::guide_data::summary },
    Entry { page: "plex", label: "Plex", icon: "tv-minimal-play", tab: "Sound & media", state: super::plex::summary },
    Entry { page: "multi-link", label: "Multi Link", icon: "ethernet-port", tab: "TV & network", state: super::multi_link::summary },
    Entry { page: "phoneremote", label: "Phone remote", icon: "smartphone", tab: "TV & network", state: super::phone_remote::summary },
    Entry { page: "gaming", label: "Gaming", icon: "gamepad-2", tab: "TV & network", state: super::gaming::summary },
    Entry { page: "beszel", label: "Beszel", icon: "gauge", tab: "TV & network", state: super::beszel::summary },
    Entry { page: "ready", label: "Ready to watch", icon: "film", tab: "Sound & media", state: super::ready::summary },
];

pub fn page() -> Page {
    Page::new("plugins", "Plugins", "plug").section("plugins").rows(rows).summary(summary)
}

fn rows(c: &Ctx) -> Vec<Row> {
    ENTRIES.iter().map(|e| Row::link(e.page).tab(tab("plugins", e.tab)).icon(e.icon).label(e.label).value(&(e.state)(c)).does(go(e.page))).collect()
}

/// The rail's live line: how many plugins are on.
fn summary(c: &Ctx) -> String {
    let on = ENTRIES.iter().filter(|e| !matches!((e.state)(c).as_str(), "Off" | "Not available")).count();
    match on {
        0 => "None on".into(),
        1 => "1 on".into(),
        n => format!("{n} on"),
    }
}

#[cfg(test)]
mod tests {
    /// Every plugin the list names is a page under Plugins, and the pages that hang below a plugin (On the TV, a camera) lead back to it.
    #[test]
    fn every_listed_plugin_hangs_under_plugins_and_its_children_under_it() {
        let pages = crate::settings::pages::all();
        let parent = |id: &str| pages.iter().find(|p| p.id == id).unwrap_or_else(|| panic!("no page {id}")).parent;
        for e in super::ENTRIES.iter() {
            assert_eq!(parent(e.page), Some("plugins"), "{}", e.page);
        }
        assert_eq!((parent("onhome"), parent("camnotify")), (Some("homeassistant"), Some("cameras")));
    }
}
