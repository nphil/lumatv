//! Locks: apps and inputs that ask for the owner's profile PIN. The set lives in `profiles/locks.json`, written only by the profile store
//! (the owner, with the owner's PIN) and read by whatever launches an app or switches an input for someone: the store's own check
//! (`POST /v1/profiles/locks/check`, for LumaTV's screens, which can ask for the PIN) and [`Gate`] (for the helper's own launches for an
//! assistant or a phone, which cannot, so a locked one is refused).
//!
//! These are LumaTV's locks. LG's own lock switches are not used: any app can turn them off without the PIN.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::SystemTime;

/// More than a household names; the file stays small.
pub const MAX_APPS: usize = 64;
pub const MAX_INPUTS: usize = 16;
const MAX_ID: usize = 128;

/// Never lockable: a lock on LumaTV's own window or the TV's Home would lock the TV's owner out of the way to the locks.
const NEVER: [&str; 2] = ["org.nphil.lumatv", "com.webos.app.home"];

/// What an app asks of the viewer's age, by the stores' general ratings. An app that is not here counts as [`UNRATED`], so an age lock
/// errs on the side of locking; the TV's own apps (`com.webos.`, `com.palm.`) are exempt unless listed.
const APP_AGES: [(&str, u8); 7] = [
    ("com.disney.disneyplus-prod", 7),
    ("netflix", 12),
    ("amazon", 12),
    ("youtube.leanback.v4", 13),
    ("com.webos.app.browser", 16),
    ("hulu", 16),
    ("com.apple.appletv", 12),
];
const UNRATED: u8 = 18;
const SYSTEM_PREFIXES: [&str; 2] = ["com.webos.", "com.palm."];

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct LockSet {
    /// Apps rated above this age are locked; none: no age lock.
    #[serde(default, rename = "maxAge", skip_serializing_if = "Option::is_none")]
    pub max_age: Option<u8>,
    #[serde(default)]
    pub apps: BTreeSet<String>,
    #[serde(default)]
    pub inputs: BTreeSet<String>,
}

pub fn app_age(id: &str) -> u8 {
    let id = id.to_ascii_lowercase();
    if let Some((_, age)) = APP_AGES.iter().find(|(a, _)| *a == id) {
        return *age;
    }
    if SYSTEM_PREFIXES.iter().any(|p| id.starts_with(p)) {
        return 0;
    }
    UNRATED
}

fn shape_ok(id: &str) -> bool {
    !id.is_empty() && id.len() <= MAX_ID && id.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

impl LockSet {
    pub fn is_empty(&self) -> bool {
        self.max_age.is_none() && self.apps.is_empty() && self.inputs.is_empty()
    }

    pub fn blocks_app(&self, id: &str) -> bool {
        if NEVER.iter().any(|n| n.eq_ignore_ascii_case(id)) {
            return false;
        }
        self.apps.iter().any(|a| a.eq_ignore_ascii_case(id)) || self.max_age.is_some_and(|m| app_age(id) > m)
    }

    pub fn blocks_input(&self, id: &str) -> bool {
        self.inputs.iter().any(|i| i.eq_ignore_ascii_case(id))
    }

    /// The set a request asks for: `patch` replaces what it names (`maxAge` null clears the age lock). A mistake in it is the reason, in words.
    pub fn patched(&self, patch: &Value) -> Result<LockSet, &'static str> {
        let mut next = self.clone();
        if let Some(v) = patch.get("maxAge") {
            next.max_age = match v {
                Value::Null => None,
                v => Some(v.as_u64().filter(|a| *a <= 18).ok_or("maxAge is an age from 0 to 18, or null")? as u8),
            };
        }
        let list = |key: &str, cap: usize| -> Result<Option<BTreeSet<String>>, &'static str> {
            let Some(v) = patch.get(key) else { return Ok(None) };
            let items = v.as_array().ok_or("apps and inputs are lists of ids")?;
            let mut out = BTreeSet::new();
            for i in items {
                let id = i.as_str().filter(|s| shape_ok(s)).ok_or("that is not an id")?;
                out.insert(id.to_owned());
            }
            if out.len() > cap { Err("too many locks") } else { Ok(Some(out)) }
        };
        if let Some(apps) = list("apps", MAX_APPS)? {
            if apps.iter().any(|a| NEVER.iter().any(|n| n.eq_ignore_ascii_case(a))) {
                return Err("LumaTV and Home cannot be locked");
            }
            next.apps = apps;
        }
        if let Some(inputs) = list("inputs", MAX_INPUTS)? {
            next.inputs = inputs;
        }
        Ok(next)
    }

    pub fn view(&self) -> Value {
        json!({"maxAge": self.max_age, "apps": self.apps, "inputs": self.inputs})
    }
}

/// The locks file as the helper's own launches read it: re-read when its modification time changes, so a lock set on the TV holds at once.
pub struct Gate {
    path: PathBuf,
    cache: Mutex<(Option<SystemTime>, LockSet)>,
}

impl Gate {
    pub fn new(data_dir: &std::path::Path) -> Gate {
        Gate { path: file_in(&data_dir.join("profiles")), cache: Mutex::new((None, LockSet::default())) }
    }

    fn current(&self) -> LockSet {
        let stamp = std::fs::metadata(&self.path).and_then(|m| m.modified()).ok();
        let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        if cache.0 != stamp {
            cache.1 = std::fs::read(&self.path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
            cache.0 = stamp;
        }
        cache.1.clone()
    }

    pub fn blocks_app(&self, id: &str) -> bool {
        self.current().blocks_app(id)
    }

    pub fn blocks_input(&self, id: &str) -> bool {
        self.current().blocks_input(id)
    }
}

pub fn file_in(root: &std::path::Path) -> PathBuf {
    root.join("locks.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_age_lock_blocks_what_is_rated_above_it_and_what_is_not_rated_but_never_the_tvs_own_windows() {
        let set = LockSet { max_age: Some(12), ..LockSet::default() };
        assert!(set.blocks_app("youtube.leanback.v4"), "13 is above 12");
        assert!(!set.blocks_app("netflix") && !set.blocks_app("com.disney.disneyplus-prod"));
        assert!(set.blocks_app("some.new.app"), "unrated counts as 18");
        assert!(!set.blocks_app("com.webos.app.settings") && !set.blocks_app("org.nphil.lumatv") && !set.blocks_app("com.webos.app.home"));
        assert!(set.blocks_app("com.webos.app.browser"), "the browser is listed at 16");
    }

    #[test]
    fn a_patch_replaces_what_it_names_and_refuses_the_tvs_own_windows_and_bad_ids() {
        let base = LockSet { max_age: Some(7), apps: ["netflix".to_owned()].into(), inputs: BTreeSet::new() };
        let next = base.patched(&json!({"maxAge": null, "inputs": ["HDMI_2"]})).unwrap();
        assert_eq!((next.max_age, next.apps.len(), next.inputs.len()), (None, 1, 1));
        assert!(next.blocks_input("hdmi_2") && next.blocks_app("Netflix"));
        assert!(base.patched(&json!({"apps": ["org.nphil.lumatv"]})).is_err());
        assert!(base.patched(&json!({"apps": ["a b"]})).is_err());
        assert!(base.patched(&json!({"maxAge": 40})).is_err());
    }
}
