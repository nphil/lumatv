//! The rail's sections, once: a section is the page of the same id, and its tabs are the tab strip of that page. The rail, the page
//! heads and the group slices' pages all read this table; nothing else names a section's title, glyph or tabs.
//!
//! A page takes its place with [`Page::section`]: the title, glyph and tabs come from here and a row names its tab by the index in
//! `tabs` (`Row::tab(n)`). Section ids are the ids pages already name as their `parent`.

pub struct Section {
    pub id: &'static str,
    pub title: &'static str,
    pub icon: &'static str,
    pub tabs: &'static [&'static str],
}

/// Proposal 1 of `design/settings-map.md`, in the rail's order. Nine rows with a live line each must fit the rail's list without scrolling
/// at 100% and 200% text (`surface::list` row heights; the test `the_nine_sections_fit_the_rail_without_scrolling`).
pub const SECTIONS: [Section; 9] = [
    Section { id: "picture", title: "Picture", icon: "image", tabs: &["Mode", "Brightness", "Colour", "Detail & motion", "Expert"] },
    Section { id: "sound", title: "Sound", icon: "volume-2", tabs: &["Output", "Mode", "Advanced", "Devices"] },
    Section { id: "inputs", title: "Inputs & channels", icon: "cable", tabs: &["Inputs", "HDMI", "Live TV", "Games"] },
    Section { id: "network", title: "Network & devices", icon: "wifi", tabs: &["Wi-Fi", "Wired", "Details", "Bluetooth"] },
    Section { id: "remote", title: "Remote & pointer", icon: "mouse-pointer-2", tabs: &["Pointer", "Keys", "Buttons", "Voice"] },
    Section { id: "look", title: "Home & look", icon: "house", tabs: &["Look", "Home", "Screensaver", "Standby"] },
    Section { id: "profiles", title: "People & access", icon: "user", tabs: &["Profiles", "AI assistants", "Privacy", "Ads & tips", "Locks"] },
    Section { id: "plugins", title: "Plugins", icon: "plug", tabs: &["Smart home", "Sound & media", "TV & network"] },
    Section { id: "system", title: "System", icon: "settings", tabs: &["Power & speed", "Panel care", "Language & time", "Accessibility", "About & updates", "Tools & reset"] },
];

/// The section with this id.
pub fn get(id: &str) -> Option<&'static Section> {
    SECTIONS.iter().find(|s| s.id == id)
}

/// The index of the tab called `tab` in the section `id` (a row's `tab(n)`): a name the section lacks is a mistake in the page.
pub fn tab(id: &str, tab: &str) -> usize {
    get(id).and_then(|s| s.tabs.iter().position(|t| *t == tab)).unwrap_or_else(|| panic!("section {id} has no tab {tab}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every section's page registers under the section's id, and a page on the rail is a section: the rail is the table.
    #[test]
    fn the_rail_is_the_section_table_in_its_order() {
        let pages = crate::settings::pages::all();
        let rail: Vec<&str> = pages.iter().filter(|p| p.rail).map(|p| p.id).collect();
        let table: Vec<&str> = SECTIONS.iter().map(|s| s.id).collect();
        assert_eq!(rail, table);
        for s in &SECTIONS {
            let p = pages.iter().find(|p| p.id == s.id).unwrap();
            assert_eq!((p.title, p.icon), (s.title, s.icon), "{}: the page wears the table's name and glyph", s.id);
        }
    }

    /// A page that has moved to the section's tabs wears exactly them; the rest are named so their group slice can finish the move.
    #[test]
    fn a_page_on_the_rail_wears_the_sections_tabs_or_is_waiting_for_its_group() {
        const WAITING: [&str; 5] = ["picture", "inputs", "network", "profiles", "system"];
        for p in crate::settings::pages::all().iter().filter(|p| p.rail) {
            let s = get(p.id).unwrap();
            assert!(p.tabs == s.tabs || WAITING.contains(&p.id), "{}: {:?} is not {:?}", p.id, p.tabs, s.tabs);
        }
    }

    #[test]
    fn a_row_finds_its_tab_by_name() {
        assert_eq!(tab("system", "Panel care"), 1);
    }
}
