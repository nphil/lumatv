//! The pages of Settings, in the rail's order and then the pages that hang under one of its sections. Each is a function from what the
//! shell knows to rows (`settings/Page*.qml` of the QML shell, row for row).

use super::page::Page;

pub mod about;
pub mod access;
pub mod ai;
pub mod ambient;
pub mod beszel;
pub mod bluetooth;
pub mod buttons;
pub mod cameras;
pub mod capture;
pub mod dashboards;
pub mod game_optimizer;
pub mod gaming;
pub mod guide_data;
pub mod ha_device;
pub mod home;
pub mod homeassistant;
pub mod inputs;
pub mod language;
pub mod logging;
pub mod audio_passthrough;
pub mod multi_link;
pub mod network;
pub mod onhome;
pub mod owner;
pub mod picture;
pub mod plex;
pub mod phone_remote;
pub mod plugin_rows;
pub mod plugins;
pub mod prewarm;
pub mod privacy;
pub mod profiles;
pub mod receiver;
pub mod remote;
pub mod saver;
pub mod sections;
pub mod sound;
pub mod ssgw;
pub mod support;
pub mod system;
pub mod themes;
pub mod tuner;
pub mod util;
pub mod voice_assistant;
pub mod weather_source;
pub mod widgets;

/// Every page: the nine sections in the table's order (`sections::SECTIONS`), then the pages that hang under one. A section whose page
/// still has its own tabs takes only the section's title and glyph (`section_head`); its group slice moves the rows to the section's
/// tabs and the page then calls `section`.
pub fn all() -> Vec<Page> {
    vec![
        picture::page().section_head("picture"),
        sound::page().section("sound"),
        inputs::page().section_head("inputs"),
        network::page().section_head("network"),
        remote::page().section("remote"),
        home::page().section("look"),
        profiles::page().section_head("profiles"),
        plugins::page(),
        system::page().section_head("system"),
        // the sections they were are now pages of the section that holds their job
        privacy::page().demoted("profiles"),
        ai::page().demoted("profiles"),
        ambient::page().demoted("picture"),
        game_optimizer::page(),
        prewarm::page(),
        privacy::held(),
        profiles::person(),
        profiles::avatars(),
        dashboards::page(),
        dashboards::detail(),
        home::popups(),
        themes::page(),
        widgets::page(),
        homeassistant::page(),
        onhome::page(),
        cameras::page(),
        cameras::notify(),
        saver::page(),
        remote::app_key(),
        phone_remote::page(),
        buttons::button(),
        system::clock(),
        system::timer_on(),
        system::timer_off(),
        language::page(),
        access::safety(),
        access::audio_guide(),
        access::audio_options(),
        access::emergency(),
        access::captions(),
        about::page(),
        logging::page(),
        beszel::page(),
        ssgw::page(),
        gaming::page(),
        multi_link::page(),
        audio_passthrough::page(),
        voice_assistant::page(),
        support::page(),
        support::delete_data(),
        support::permissions(),
        capture::page(),
        picture::fine_tune(),
        picture::white_balance(),
        picture::signalling(),
        sound::equalizer(),
        sound::hdmi_audio(),
        sound::usb(),
        receiver::page(),
        inputs::channels(),
        tuner::page(),
        guide_data::page(),
        plex::page(),
        ha_device::page(),
        bluetooth::audio(),
        bluetooth::hid(),
        bluetooth::audio_device(),
        bluetooth::hid_device(),
        network::wifi(),
        network::ip(),
    ]
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    /// Every Lucide glyph a Settings row names is one the module ships (a name that is not there draws nothing).
    #[test]
    fn every_icon_a_settings_page_names_is_in_the_icon_set() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let have = root.join("../../compositor/assets/ui/icons/lucide");
        assert!(have.is_dir(), "the icon set is at {have:?}");
        let mut missing = Vec::new();
        let mut files = vec![root.join("src/settings")];
        while let Some(p) = files.pop() {
            if p.is_dir() {
                files.extend(std::fs::read_dir(&p).unwrap().map(|e| e.unwrap().path()));
                continue;
            }
            if p.extension().is_none_or(|e| e != "rs") {
                continue;
            }
            let text = std::fs::read_to_string(&p).unwrap();
            for marker in [".icon(\"", ".value_icon(\"", "icon: \"", "icon(\""] {
                for (at, _) in text.match_indices(marker) {
                    let name: String = text[at + marker.len()..].chars().take_while(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '-').collect();
                    if name.is_empty() || !text[at + marker.len() + name.len()..].starts_with('"') {
                        continue;
                    }
                    if !have.join(format!("{name}.png")).is_file() {
                        missing.push(format!("{} in {}", name, p.file_name().unwrap().to_string_lossy()));
                    }
                }
            }
        }
        // the glyphs the page of one camera takes from the Cameras app's words
        for kind in crate::cameras::words::KINDS {
            let name = crate::cameras::words::kind_icon(kind);
            if !have.join(format!("{name}.png")).is_file() {
                missing.push(format!("{name} for {kind}"));
            }
        }
        missing.sort();
        missing.dedup();
        assert!(missing.is_empty(), "icons not in the set: {missing:?}");
    }

    fn have() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../compositor/assets/ui/icons/lucide")
    }

    /// Steps past a string literal whose opening quote was just read.
    fn skip_string(chars: &mut std::str::CharIndices) {
        loop {
            match chars.next() {
                Some((_, '\\')) => {
                    chars.next();
                }
                Some((_, '"')) | None => return,
                _ => {}
            }
        }
    }

    /// The arguments of the call whose `(` is at `open`, split at the commas outside any bracket or string.
    fn call_args(text: &str, open: usize) -> Vec<&str> {
        let (mut out, mut depth, mut start) = (Vec::new(), 0i32, open + 1);
        let mut chars = text[open..].char_indices();
        while let Some((i, c)) = chars.next() {
            let i = open + i;
            match c {
                '"' => skip_string(&mut chars),
                '\'' if text[i..].starts_with("'\"'") => {
                    chars.next();
                    chars.next();
                }
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => {
                    depth -= 1;
                    if depth == 0 {
                        out.push(text[start..i].trim());
                        return out;
                    }
                }
                ',' if depth == 1 => {
                    out.push(text[start..i].trim());
                    start = i + 1;
                }
                _ => {}
            }
        }
        out
    }

    /// The icon a page passes to a helper (`plugin_rows(c, PROXY, "bluetooth", ..)`, `theme_seg("layer", 0, "layers", ..)`) is not
    /// written after `.icon(`, so the scan above misses it: find each function with a parameter named `icon` and read that argument at
    /// every call that spells it as a literal. A private function is looked for in its own file, a public one in all.
    #[test]
    fn every_icon_a_page_hands_to_a_helper_is_in_the_icon_set() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut texts = Vec::new();
        let mut dirs = vec![root.join("src/settings")];
        while let Some(p) = dirs.pop() {
            if p.is_dir() {
                dirs.extend(std::fs::read_dir(&p).unwrap().map(|e| e.unwrap().path()));
            } else if p.extension().is_some_and(|e| e == "rs") {
                let text = std::fs::read_to_string(&p).unwrap();
                let live = text.split("#[cfg(test)]").next().unwrap().to_string();
                texts.push((p.file_name().unwrap().to_string_lossy().to_string(), live));
            }
        }
        // (file it is defined in or "" for any, the call as spelled, the position of its icon)
        let mut takers: Vec<(String, String, usize)> = vec![(String::new(), "Field::new(".into(), 3)];
        for (file, text) in &texts {
            for (at, _) in text.match_indices("fn ") {
                let rest = &text[at + 3..];
                let name: String = rest.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
                let after = &rest[name.len()..];
                if name.is_empty() || name == "new" || !(after.starts_with('(') || after.starts_with('<')) {
                    continue;
                }
                let Some(open) = rest.find('(') else { continue };
                let params: Vec<&str> = call_args(rest, open).into_iter().filter(|p| !p.contains("self")).collect();
                if let Some(i) = params.iter().position(|p| p.starts_with("icon:")) {
                    let public = text[..at].trim_end().ends_with("pub");
                    takers.push((if public { String::new() } else { file.clone() }, format!("{name}("), i));
                }
            }
        }
        let have = have();
        let mut missing = Vec::new();
        for (file, text) in &texts {
            for (home, call, index) in &takers {
                if !home.is_empty() && home != file {
                    continue;
                }
                for (at, _) in text.match_indices(call.as_str()) {
                    let before = &text[..at];
                    let a_method_or_a_longer_name = before.ends_with(|c: char| c.is_alphanumeric() || c == '_' || c == '.');
                    if before.ends_with("fn ") || (a_method_or_a_longer_name && !call.contains("::")) {
                        continue;
                    }
                    let args = call_args(text, at + call.len() - 1);
                    let Some(name) = args.get(*index).and_then(|a| a.strip_prefix('"')).and_then(|a| a.strip_suffix('"')) else { continue };
                    if !name.is_empty() && !have.join(format!("{name}.png")).is_file() {
                        missing.push(format!("{name} in {file} ({call})"));
                    }
                }
            }
        }
        missing.sort();
        missing.dedup();
        assert!(missing.is_empty(), "icons not in the set: {missing:?}");
    }

    /// The glyphs the rows really draw: each page's rows, as it builds them with nothing known, name an icon the module ships. Covers the
    /// page's own icon, a row's, the mark before its value, its choices and its cards.
    #[test]
    fn every_icon_a_built_row_carries_is_in_the_icon_set() {
        let have = have();
        let w = crate::settings::ctx::fixtures::World::new(crate::host::sio::Sio::new(0));
        let mut missing = Vec::new();
        for page in super::all() {
            let mut names = vec![page.icon.to_string()];
            for row in (page.rows)(&w.ctx()) {
                names.push(row.icon.clone());
                names.push(row.value_icon.clone());
                // a Themes card's "icon" is `theme:<mode>:<id>`, a thumbnail the surface draws (rows.rs tells it by this prefix), not a glyph
                names.extend(row.cards.iter().map(|c| c.icon.clone()).filter(|i| !i.starts_with("theme:")));
                names.extend(row.preview.iter().map(|p| p.icon.clone()));
            }
            for name in names.into_iter().filter(|n| !n.is_empty()) {
                if !have.join(format!("{name}.png")).is_file() {
                    missing.push(format!("{name} on {}", page.id));
                }
            }
        }
        missing.sort();
        missing.dedup();
        assert!(missing.is_empty(), "icons not in the set: {missing:?}");
    }
}
