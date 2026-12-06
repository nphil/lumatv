//! LG's AI brightness kept off, in every picture mode.
//!
//! It reads the room's light and moves the picture with it, which fights Auto brightness (`autobright`) and does the same job worse.
//! The settings service keeps it per picture mode and input (category `aiPicture`, key `ai_Brightness`, dimension `pictureMode` and
//! `input`). The subscription answers for the mode in force and again whenever that or the value changes, so a mode coming into force
//! or anything turning the value back on (a picture reset, a preset, LG's own menu) is answered with an `off` write. The first answer
//! for an input also sweeps every mode LG lists for it, so a mode not yet used is off before it is. Nothing is remembered or put back.

use crate::ctx::Ctx;
use crate::luna::Follow;
use crate::paneldim::Settings;
use crate::refreshguard::LunaSource;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::io;
use std::sync::mpsc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const READ_URI: &str = "luna://com.webos.service.settings/getSystemSettings";
const WRITE_URI: &str = "luna://com.webos.service.settings/setSystemSettings";
const DESC_URI: &str = "luna://com.webos.service.settings/getSystemSettingDesc";
const CATEGORY: &str = "aiPicture";
const KEY: &str = "ai_Brightness";
const WATCH: &str = r#"{"category":"aiPicture","keys":["ai_Brightness"],"subscribe":true}"#;
/// How long before a dropped subscription is started again.
const RETRY: Duration = Duration::from_secs(10);

pub struct Keeper {
    tv: Box<dyn Settings + Send>,
    /// The inputs whose modes have all been looked at.
    swept: BTreeSet<String>,
}

fn is_on(reply: &Value) -> bool {
    reply.pointer(&format!("/settings/{KEY}")).and_then(Value::as_str) == Some("on")
}

impl Keeper {
    pub fn new(tv: Box<dyn Settings + Send>) -> Self {
        Self { tv, swept: BTreeSet::new() }
    }

    /// An answer of the subscription: the value in the mode and input in force.
    pub fn seen(&mut self, reply: &Value) {
        let d = reply.get("dimension");
        let s = |k: &str| d.and_then(|d| d.get(k)).and_then(Value::as_str).filter(|v| !v.is_empty());
        let (Some(mode), Some(input)) = (s("pictureMode"), s("input")) else { return };
        if is_on(reply) {
            self.off(mode, input);
        }
        if !self.swept.contains(input) {
            self.sweep(input);
        }
    }

    /// Every mode LG lists, in `input`. A mode the service cannot answer for is skipped; a failed call stops the sweep to be tried at the
    /// next answer of the subscription.
    fn sweep(&mut self, input: &str) {
        let modes = match self.modes() {
            Ok(modes) => modes,
            Err(e) => return crate::log_warn!("lg ai brightness: listing the picture modes: {e}"),
        };
        self.swept.insert(input.to_owned());
        for mode in modes {
            let dimension = json!({"pictureMode": mode, "input": input});
            match self.tv.call(READ_URI, &json!({"category": CATEGORY, "keys": [KEY], "dimension": dimension})) {
                Ok(r) if is_on(&r) => self.off(&mode, input),
                Ok(_) => {}
                Err(e) => {
                    crate::log_warn!("lg ai brightness: reading {mode}/{input}: {e}");
                    self.swept.remove(input);
                    return;
                }
            }
        }
    }

    fn modes(&self) -> Result<Vec<String>, String> {
        let r = self.tv.call(DESC_URI, &json!({"category": "picture", "keys": ["pictureMode"]}))?;
        let list = r.pointer("/results/0/values/arrayExt").and_then(Value::as_array).ok_or_else(|| format!("no list: {r}"))?;
        Ok(list.iter().filter_map(|m| m.get("value").and_then(Value::as_str)).map(str::to_owned).collect())
    }

    fn off(&self, mode: &str, input: &str) {
        let payload = json!({"category": CATEGORY, "settings": {KEY: "off"}, "dimension": {"pictureMode": mode, "input": input}});
        match self.tv.call(WRITE_URI, &payload) {
            Ok(r) if r.get("returnValue").and_then(Value::as_bool) == Some(true) => crate::log_info!("lg ai brightness: off in {mode}/{input}"),
            Ok(r) => crate::log_warn!("lg ai brightness: {mode}/{input} refused: {r}"),
            Err(e) => crate::log_warn!("lg ai brightness: {mode}/{input}: {e}"),
        }
    }
}

pub fn spawn(ctx: &Ctx) -> io::Result<JoinHandle<()>> {
    let ctx = ctx.clone();
    thread::Builder::new().name("lgai".to_owned()).stack_size(256 * 1024).spawn(move || run(&ctx))
}

fn run(ctx: &Ctx) {
    let (tx, rx) = mpsc::channel::<Option<Value>>();
    {
        let tx = tx.clone();
        ctx.stop.on_stop(move || {
            let _ = tx.send(None);
        });
    }
    let luna = ctx.config.luna.send.clone();
    let mut keeper = Keeper::new(Box::new(LunaSource::new(&luna)));
    let mut follow: Option<Follow> = None;
    let mut retry_at = Instant::now();
    loop {
        let now = Instant::now();
        if follow.as_ref().is_none_or(|f| !f.alive()) && now >= retry_at {
            let reply_tx = tx.clone();
            follow = Follow::start("lgai", &luna, READ_URI, WATCH, Box::new(move |reply| {
                let _ = reply_tx.send(Some(reply.clone()));
            }))
            .map_err(|e| crate::log_warn!("lg ai brightness: subscribing: {e}"))
            .ok();
            retry_at = now + RETRY;
        }
        match rx.recv_timeout(RETRY) {
            Ok(Some(reply)) => keeper.seen(&reply),
            Ok(None) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use parking_lot::Mutex;
    use std::collections::BTreeMap;
    use std::sync::Arc;

    /// The settings service: AI brightness per mode and input, a list of modes, and the calls made.
    #[derive(Default)]
    struct State {
        values: BTreeMap<(String, String), String>,
        refuse: Option<String>,
        writes: Vec<(String, String)>,
        reads: usize,
    }

    #[derive(Clone, Default)]
    struct Tv(Arc<Mutex<State>>);

    impl Tv {
        fn with(modes: &[(&str, &str)]) -> Tv {
            let tv = Tv::default();
            for (mode, value) in modes {
                tv.0.lock().values.insert(((*mode).into(), "default".into()), (*value).into());
            }
            tv
        }
        fn value(&self, mode: &str, input: &str) -> String {
            self.0.lock().values[&(mode.to_owned(), input.to_owned())].clone()
        }
    }

    impl Settings for Tv {
        fn call(&self, uri: &str, payload: &Value) -> Result<Value, String> {
            let mut s = self.0.lock();
            let d = &payload["dimension"];
            let key = (d["pictureMode"].as_str().unwrap_or("").to_owned(), d["input"].as_str().unwrap_or("").to_owned());
            match uri {
                DESC_URI => {
                    let names: BTreeSet<&String> = s.values.keys().map(|(m, _)| m).collect();
                    let modes: Vec<Value> = names.into_iter().map(|m| json!({"value": m})).collect();
                    Ok(json!({"returnValue": true, "results": [{"values": {"arrayExt": modes}}]}))
                }
                READ_URI => {
                    s.reads += 1;
                    let v = s.values.get(&key).cloned().unwrap_or_else(|| "off".into());
                    Ok(json!({"returnValue": true, "dimension": d, "settings": {KEY: v}}))
                }
                WRITE_URI if s.refuse.as_deref() == Some(key.0.as_str()) => Ok(json!({"returnValue": false})),
                WRITE_URI => {
                    s.values.insert(key.clone(), payload["settings"][KEY].as_str().unwrap().to_owned());
                    s.writes.push(key);
                    Ok(json!({"returnValue": true}))
                }
                _ => Err(format!("unexpected {uri}")),
            }
        }
    }

    fn answer(mode: &str, input: &str, value: &str) -> Value {
        json!({"returnValue": true, "dimension": {"pictureMode": mode, "input": input}, "settings": {KEY: value}})
    }

    #[test]
    fn the_mode_in_force_and_every_other_mode_of_its_input_are_turned_off() {
        let tv = Tv::with(&[("eco", "on"), ("sports", "on"), ("filmMaker", "off"), ("dolbyHdrVivid", "on")]);
        let mut keeper = Keeper::new(Box::new(tv.clone()));
        keeper.seen(&answer("eco", "default", "on"));
        for mode in ["eco", "sports", "filmMaker", "dolbyHdrVivid"] {
            assert_eq!(tv.value(mode, "default"), "off", "{mode}");
        }
        assert_eq!(tv.0.lock().writes.len(), 3, "the one already off is not written");
    }

    #[test]
    fn anything_turning_it_back_on_is_turned_off_again_without_another_sweep() {
        let tv = Tv::with(&[("eco", "off"), ("sports", "off")]);
        let mut keeper = Keeper::new(Box::new(tv.clone()));
        keeper.seen(&answer("eco", "default", "off"));
        let reads = tv.0.lock().reads;
        tv.0.lock().values.insert(("eco".into(), "default".into()), "on".into());
        keeper.seen(&answer("eco", "default", "on"));
        assert_eq!((tv.value("eco", "default"), tv.0.lock().reads), ("off".into(), reads));
    }

    #[test]
    fn a_new_input_is_swept_once_and_a_refused_mode_does_not_stop_the_rest() {
        let tv = Tv::with(&[("eco", "off"), ("sports", "off")]);
        tv.0.lock().values.insert(("eco".into(), "hdmi1".into()), "on".into());
        tv.0.lock().values.insert(("sports".into(), "hdmi1".into()), "on".into());
        tv.0.lock().refuse = Some("eco".into());
        let mut keeper = Keeper::new(Box::new(tv.clone()));
        keeper.seen(&answer("eco", "hdmi1", "on"));
        assert_eq!((tv.value("eco", "hdmi1"), tv.value("sports", "hdmi1")), ("on".into(), "off".into()));
        let reads = tv.0.lock().reads;
        keeper.seen(&answer("sports", "hdmi1", "off"));
        assert_eq!(tv.0.lock().reads, reads, "swept already");
    }
}
