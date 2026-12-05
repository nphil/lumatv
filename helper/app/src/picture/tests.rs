use super::*;
use std::sync::Arc;

#[derive(Default)]
struct State {
    mode: String,
    input: String,
    range: String,
    /// Mode, key, value: what the service holds.
    values: BTreeMap<String, BTreeMap<String, String>>,
    mode_writes: Vec<String>,
    key_writes: usize,
    /// Reads of the picture in force, mode writes tried, and mode writes to fail with a timeout before one goes through.
    reads: usize,
    attempts: usize,
    fail_writes: usize,
    /// What the compositor was told and what was written, in order.
    events: Vec<String>,
}

#[derive(Default)]
struct Tv(Mutex<State>);

impl Settings for Arc<Tv> {
    fn call(&self, uri: &str, payload: &Value) -> Result<Value, String> {
        let mut s = self.0.lock();
        let dim = payload.get("dimension");
        if uri == READ_URI {
            let Some(mode) = dim.and_then(|d| d["pictureMode"].as_str()) else {
                s.reads += 1;
                return Ok(json!({"returnValue": true, "settings": {"pictureMode": s.mode}, "dimension": {"input": s.input, "dynamicRange": s.range}}));
            };
            let have = s.values.get(mode).cloned().unwrap_or_default();
            let keys: Vec<&str> = payload["keys"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
            let settings: Map<String, Value> = keys.iter().filter_map(|k| have.get(*k).map(|v| ((*k).to_owned(), json!(v)))).collect();
            let missing: Vec<&&str> = keys.iter().filter(|k| !have.contains_key(**k)).collect();
            return Ok(json!({"returnValue": missing.is_empty(), "settings": settings, "errorKey": missing}));
        }
        let settings = payload["settings"].as_object().unwrap();
        match dim.and_then(|d| d["pictureMode"].as_str()) {
            Some(mode) => {
                s.key_writes += 1;
                let entry = s.values.entry(mode.to_owned()).or_default();
                for (k, v) in settings {
                    entry.insert(k.clone(), v.as_str().unwrap().to_owned());
                }
            }
            None => {
                s.attempts += 1;
                let mode = settings["pictureMode"].as_str().unwrap().to_owned();
                s.events.push(format!("write {mode}"));
                if s.fail_writes > 0 {
                    s.fail_writes -= 1;
                    return Err("luna-send did not answer".into());
                }
                s.mode.clone_from(&mode);
                s.mode_writes.push(mode);
            }
        }
        Ok(json!({"returnValue": true}))
    }
}

/// The compositor's veil, as the engine tells it.
struct Told(Arc<Tv>);

impl Cover for Told {
    fn hold(&mut self, on: bool) {
        self.0.0.lock().events.push(format!("cover {}", if on { "on" } else { "off" }));
    }
}

fn ctx(mode: &str) -> Context {
    Context { mode: mode.into(), input: APPS_INPUT.into(), range: "sdr".into() }
}

fn film(app: &str) -> Option<Video> {
    Some(Video { app: app.into(), hdr: "none".into(), full: true })
}

const MARQUEE: &str = "com.beb.plxnative";

struct Rig {
    tv: Arc<Tv>,
    e: Engine,
    t0: Instant,
}

impl Rig {
    /// The TV in `mode`, nothing playing, the slots `ui` and `video` saved.
    fn new(mode: &str, ui: Option<&str>, video: Option<&str>) -> Self {
        let tv = Arc::new(Tv::default());
        {
            let mut s = tv.0.lock();
            s.mode = mode.into();
            s.input = APPS_INPUT.into();
            s.range = "sdr".into();
        }
        let saved = Saved { ui: ui.map(Into::into), video: video.map(Into::into), ..Saved::default() };
        let mut e = Engine::new(Box::new(tv.clone()), saved, None, vec!["com.brand.app".into()], true);
        e.set_cover(Box::new(Told(tv.clone())));
        let t0 = Instant::now();
        e.picture(t0, ctx(mode));
        e.video(t0, None);
        Self { tv, e, t0 }
    }

    fn at(&self, ms: u64) -> Instant {
        self.t0 + Duration::from_millis(ms)
    }

    fn tick(&mut self, ms: u64) {
        self.e.tick(self.at(ms));
    }

    /// The subscription reporting the mode the TV is in now.
    fn echo(&mut self, ms: u64) {
        let mode = self.tv.0.lock().mode.clone();
        self.e.picture(self.at(ms), ctx(&mode));
    }

    fn writes(&self) -> Vec<String> {
        self.tv.0.lock().mode_writes.clone()
    }

    fn events(&self) -> Vec<String> {
        self.tv.0.lock().events.clone()
    }
}

#[test]
fn playback_switches_to_the_video_slot_and_back() {
    let mut r = Rig::new("filmMaker", Some("eco"), Some("filmMaker"));
    r.tick(0);
    r.echo(100);
    assert_eq!(r.writes(), ["eco"]);
    r.e.video(r.at(10_000), film(MARQUEE));
    r.tick(11_900);
    assert_eq!(r.writes(), ["eco"], "under PLAY");
    r.tick(12_000);
    r.echo(12_100);
    assert_eq!(r.writes(), ["eco", "filmMaker"]);
    assert_eq!(r.e.active(), Some(Slot::Video));
    r.e.video(r.at(20_000), None);
    r.tick(22_900);
    assert_eq!(r.writes().len(), 2, "under STOP");
    r.tick(23_000);
    assert_eq!(r.writes(), ["eco", "filmMaker", "eco"]);
}

#[test]
fn short_windowed_or_own_video_changes_nothing() {
    let mut r = Rig::new("eco", Some("eco"), Some("filmMaker"));
    r.e.video(r.at(1_000), film(MARQUEE));
    r.e.video(r.at(2_500), None);
    r.tick(10_000);
    r.e.video(r.at(11_000), Some(Video { app: MARQUEE.into(), hdr: "none".into(), full: false }));
    r.tick(20_000);
    for own in ["org.nphil.lumatv", "com.brand.app", "com.webos.app.home"] {
        r.e.video(r.at(21_000), film(own));
        r.tick(30_000);
    }
    assert!(r.writes().is_empty());
}

#[test]
fn hdr_is_left_to_lg() {
    let mut r = Rig::new("eco", Some("eco"), Some("filmMaker"));
    r.e.video(r.at(1_000), Some(Video { app: MARQUEE.into(), hdr: "HDR10".into(), full: true }));
    r.e.picture(r.at(1_200), Context { mode: "hdrFilmMaker".into(), input: APPS_INPUT.into(), range: "hdr".into() });
    r.tick(10_000);
    assert!(r.writes().is_empty());
    assert_eq!(r.e.status()["hold"], "hdr");
    assert_eq!(r.e.saved().video.as_deref(), Some("filmMaker"), "an HDR mode is never a slot's");
}

#[test]
fn games_are_left_alone() {
    let mut r = Rig::new("filmMaker", Some("eco"), Some("filmMaker"));
    r.e.set_game(true);
    r.tick(5_000);
    r.e.picture(r.at(6_000), ctx("cinema"));
    r.tick(10_000);
    assert!(r.writes().is_empty());
    assert_eq!(r.e.saved().ui.as_deref(), Some("eco"), "a change in a game is not learned");
    r.e.set_game(false);
    r.e.picture(r.at(11_000), ctx("game"));
    r.tick(20_000);
    assert!(r.writes().is_empty(), "LG's Game mode (ALLM) stays");
}

#[test]
fn a_manual_change_becomes_the_slot_choice() {
    let mut r = Rig::new("eco", Some("eco"), Some("filmMaker"));
    r.e.picture(r.at(1_000), ctx("cinema"));
    assert_eq!(r.e.saved().ui.as_deref(), Some("cinema"));
    r.e.video(r.at(2_000), film(MARQUEE));
    // LG's own switch as the film starts (Filmmaker Auto Start), the echo of LumaTV's write, and a change while the switch settles
    // are not choices
    r.e.picture(r.at(2_500), ctx("expert1"));
    assert_eq!(r.e.saved().ui.as_deref(), Some("cinema"));
    r.tick(4_000);
    r.echo(4_200);
    r.e.picture(r.at(6_000), ctx("expert2"));
    assert_eq!(r.e.saved().video.as_deref(), Some("filmMaker"));
    r.e.picture(r.at(10_000), ctx("normal"));
    assert_eq!(r.e.saved().video.as_deref(), Some("normal"));
    assert_eq!(r.e.saved().ui.as_deref(), Some("cinema"));
}

#[test]
fn writes_are_rate_limited_and_back_off() {
    let mut r = Rig::new("filmMaker", Some("eco"), Some("filmMaker"));
    // the mode is taken away by a context change each time: never learned, enforced again each time it is allowed
    for i in 0..30u64 {
        r.tick(i * 1_000);
        r.echo(i * 1_000 + 100);
        r.e.picture(r.at(i * 1_000 + 200), Context { mode: "filmMaker".into(), input: "hdmi2".into(), range: "sdr".into() });
        r.tv.0.lock().mode = "filmMaker".into();
        r.e.picture(r.at(i * 1_000 + 300), ctx("filmMaker"));
    }
    assert_eq!(r.writes().len(), PER_MINUTE);

    // writes that never show stop after three for BACKOFF
    let mut r = Rig::new("filmMaker", Some("eco"), Some("filmMaker"));
    for s in 0..30u64 {
        r.tv.0.lock().mode = "filmMaker".into();
        r.tick(s * 1_000);
    }
    assert_eq!(r.writes().len(), 3);
    assert!(r.e.status()["error"].is_string());
}

#[test]
fn turning_separate_off_puts_the_video_mode_back() {
    let mut r = Rig::new("eco", Some("eco"), Some("filmMaker"));
    r.e.set_separate(r.at(1_000), false);
    r.echo(1_100);
    assert_eq!(r.writes(), ["filmMaker"]);
    r.e.video(r.at(2_000), film(MARQUEE));
    r.e.video(r.at(10_000), None);
    r.tick(20_000);
    assert_eq!(r.writes(), ["filmMaker"]);
    r.e.picture(r.at(30_000), ctx("cinema"));
    assert_eq!(r.e.saved().video.as_deref(), Some("cinema"), "off: the one mode is the video slot's");
}

#[test]
fn a_preset_is_journalled_and_restored_exactly() {
    let mut r = Rig::new("eco", Some("filmMaker"), Some("filmMaker"));
    let eco: BTreeMap<String, String> =
        [("backlight", "77"), ("contrast", "100"), ("energySaving", "off"), ("color", "60"), ("colorGamut", "dynamic"), ("gamma", "medium")]
            .into_iter()
            .map(|(k, v)| (k.to_owned(), v.to_owned()))
            .collect();
    r.tv.0.lock().values.insert("eco".into(), eco.clone());
    r.e.command(r.at(1_000), Cmd::Preset("lumaVivid".into())).unwrap();
    {
        let s = r.tv.0.lock();
        let now = &s.values["eco"];
        assert_eq!((now["backlight"].as_str(), now["contrast"].as_str(), now["energySaving"].as_str()), ("75", "85", "auto"));
        assert_eq!(now.len(), eco.len(), "keys the mode lacks are not written");
    }
    // a second preset write keeps the first originals
    r.e.command(r.at(2_000), Cmd::Preset("lumaVivid".into())).unwrap();
    let journal = &r.e.saved().journal["eco"];
    assert_eq!(journal.len(), eco.len());
    assert_eq!(journal["backlight"], "77");
    assert_eq!(r.e.saved().applied["eco"], "lumaVivid");
    assert_eq!(r.e.saved().ui.as_deref(), Some("eco"), "a preset becomes the slot in force's choice");
    r.e.command(r.at(3_000), Cmd::Restore("eco".into())).unwrap();
    assert_eq!(r.tv.0.lock().values["eco"], eco);
    assert!(r.e.saved().journal.is_empty() && r.e.saved().applied.is_empty());
}

#[test]
fn the_first_run_gives_the_shell_lumatv_vivid() {
    let mut r = Rig::new("filmMaker", None, None);
    r.tv.0.lock().values.insert("eco".into(), [("color".to_owned(), "60".to_owned()), ("colorGamut".to_owned(), "dynamic".to_owned())].into());
    r.tick(0);
    assert_eq!(r.e.saved().video.as_deref(), Some("filmMaker"));
    assert_eq!(r.e.saved().ui.as_deref(), Some("eco"));
    assert_eq!(r.tv.0.lock().values["eco"]["colorGamut"], "native");
    assert_eq!(r.writes(), ["eco"]);
}

#[test]
fn reads_videooutput_and_the_picture_subscription() {
    // as the TV answered while Marquee played (2026-11-21)
    let reply = json!({"video": [
        {"sink": "MAIN", "connected": true, "muted": false, "appId": MARQUEE, "fullScreen": true,
         "displayOutput": {"width": 3840, "height": 2160}, "videoInfo": {"hdrType": "none", "contentType": "movie"}},
        {"sink": "SUB0", "connected": false}
    ]});
    assert_eq!(Video::parse(&reply), Some(film(MARQUEE)));
    assert_eq!(Video::parse(&json!({"video": [{"sink": "MAIN", "connected": false}]})), Some(None));
    // a 2:1 film letterboxed by Marquee: LG says it is not full screen, but it fills the width
    let letterboxed = json!({"video": [{"sink": "MAIN", "connected": true, "muted": false, "appId": MARQUEE, "fullScreen": false,
        "displayOutput": {"x": 0, "y": 120, "width": 3840, "height": 1920}, "videoInfo": {"hdrType": "none"}}]});
    assert_eq!(Video::parse(&letterboxed), Some(film(MARQUEE)));
    let corner = json!({"video": [{"sink": "MAIN", "connected": true, "muted": false, "appId": MARQUEE, "fullScreen": false,
        "displayOutput": {"x": 2560, "y": 1440, "width": 1280, "height": 720}, "videoInfo": {"hdrType": "none"}}]});
    assert_eq!(Video::parse(&corner).map(|v| v.map(|v| v.full)), Some(Some(false)));
    let picture = json!({"settings": {"pictureMode": "filmMaker"}, "dimension": {"input": "default", "dynamicRange": "sdr"}, "subscribed": true});
    assert_eq!(Context::parse(&picture), Some(ctx("filmMaker")));
}

const NETFLIX: &str = "netflix";
const HOME: &str = "com.webos.app.home";

#[test]
fn the_app_in_front_is_written_at_once_with_no_read_first() {
    let mut r = Rig::new("eco", Some("eco"), Some("filmMaker"));
    r.e.set_live(true);
    r.tick(0);
    r.e.set_front(r.at(10_000), Some(NETFLIX.into()));
    r.tick(10_000);
    assert_eq!(r.writes(), ["filmMaker"], "no wait and no playback needed");
    assert_eq!(r.tv.0.lock().reads, 0, "the subscription says which picture is in force");
    r.echo(10_040);
    assert_eq!(r.e.active(), Some(Slot::Video));
    assert_eq!(r.e.status()["last"]["afterFrontMs"], 40);
    r.e.set_front(r.at(20_000), Some(HOME.into()));
    r.tick(20_000);
    assert_eq!(r.writes(), ["filmMaker", "eco"], "Home takes the ui slot as it comes up");
    // without the subscriptions the picture is read first
    r.echo(20_040);
    r.e.set_live(false);
    r.e.set_front(r.at(30_000), Some(NETFLIX.into()));
    r.tick(30_000);
    assert_eq!(r.tv.0.lock().reads, 1);
    assert_eq!(r.writes().len(), 3);
}

#[test]
fn a_switch_the_app_in_front_asks_for_is_covered_from_before_its_write_until_it_shows() {
    let mut r = Rig::new("eco", Some("eco"), Some("filmMaker"));
    r.e.set_live(true);
    r.tick(0);
    assert!(r.events().is_empty(), "nothing to switch, nothing to cover");
    r.e.set_front(r.at(10_000), Some(NETFLIX.into()));
    r.tick(10_000);
    assert_eq!(r.events(), ["cover on", "write filmMaker"], "told before the write, which is the slow part");
    r.tick(10_100);
    assert_eq!(r.events().len(), 2, "still waiting for the TV to show it");
    r.echo(10_150);
    r.tick(10_150);
    assert_eq!(r.events(), ["cover on", "write filmMaker", "cover off"]);
}

#[test]
fn a_cancelled_launch_stays_covered_until_the_last_mode_shows_and_a_second_switch_is_told_again() {
    let mut r = Rig::new("eco", Some("eco"), Some("filmMaker"));
    r.e.set_live(true);
    r.tick(0);
    r.e.set_front(r.at(10_000), Some(NETFLIX.into()));
    r.tick(10_000);
    r.e.set_front(r.at(10_030), Some(HOME.into()));
    r.tick(10_030);
    r.e.picture(r.at(10_050), ctx("filmMaker"));
    r.tick(10_050);
    assert_eq!(r.events(), ["cover on", "write filmMaker", "cover on", "write eco"], "the first mode showing is not the end");
    r.e.picture(r.at(10_070), ctx("eco"));
    r.tick(10_070);
    assert_eq!(r.events().last().map(String::as_str), Some("cover off"));
    // a later switch is told again, whatever came before
    r.e.set_front(r.at(20_000), Some(NETFLIX.into()));
    r.tick(20_000);
    assert_eq!(&r.events()[5..], ["cover on", "write filmMaker"]);
}

#[test]
fn a_failed_write_lets_the_cover_go_and_its_retry_covers_again() {
    let mut r = Rig::new("eco", Some("eco"), Some("filmMaker"));
    r.e.set_live(true);
    r.tick(0);
    r.tv.0.lock().fail_writes = 1;
    r.e.set_front(r.at(10_000), Some(NETFLIX.into()));
    r.tick(10_000);
    assert_eq!(r.events(), ["cover on", "write filmMaker", "cover off"], "no veil is held for a write that did not go through");
    r.tick(10_500);
    assert_eq!(&r.events()[3..], ["cover on", "write filmMaker"]);
}

#[test]
fn home_is_the_ui_slot_even_while_video_still_plays_behind_it() {
    let mut r = Rig::new("eco", Some("eco"), Some("filmMaker"));
    r.e.video(r.at(1_000), film(MARQUEE));
    r.tick(3_000);
    r.echo(3_040);
    assert_eq!(r.writes(), ["filmMaker"]);
    r.e.set_front(r.at(10_000), Some(HOME.into()));
    r.tick(10_000);
    assert_eq!(r.writes(), ["filmMaker", "eco"]);
    r.echo(10_040);
    r.tick(30_000);
    assert_eq!(r.writes().len(), 2);
}

#[test]
fn quick_switches_each_write_and_end_in_the_mode_of_the_app_in_front() {
    let mut r = Rig::new("eco", Some("eco"), Some("filmMaker"));
    r.e.set_live(true);
    r.tick(0);
    for (at, app) in [(0, NETFLIX), (50, HOME), (100, NETFLIX), (150, HOME)] {
        r.e.set_front(r.at(10_000 + at), Some(app.into()));
        r.tick(10_000 + at);
        r.echo(10_000 + at + 20);
    }
    assert_eq!(r.writes(), ["filmMaker", "eco", "filmMaker", "eco"], "no wait, no rate limit");
    assert_eq!(r.e.active(), Some(Slot::Ui));
}

#[test]
fn a_change_of_mind_overtakes_the_write_in_flight_and_its_echo_is_not_a_choice() {
    let mut r = Rig::new("eco", Some("eco"), Some("filmMaker"));
    r.e.set_live(true);
    r.tick(0);
    r.e.set_front(r.at(10_000), Some(NETFLIX.into()));
    r.tick(10_000);
    // the launch is cancelled before the TV has shown the first mode
    r.e.set_front(r.at(10_030), Some(HOME.into()));
    r.tick(10_030);
    assert_eq!(r.writes(), ["filmMaker", "eco"], "the write in flight does not hold the second back");
    r.e.picture(r.at(10_050), ctx("filmMaker"));
    r.tick(10_050);
    r.e.picture(r.at(10_070), ctx("eco"));
    r.tick(15_000);
    assert_eq!(r.writes().len(), 2, "nothing is written again once the last shows");
    assert_eq!(r.e.active(), Some(Slot::Ui));
    assert_eq!(r.e.saved().ui.as_deref(), Some("eco"));
    assert_eq!(r.e.saved().video.as_deref(), Some("filmMaker"));
}

#[test]
fn a_switch_held_back_by_another_input_is_written_when_the_picture_is_back() {
    let mut r = Rig::new("eco", Some("eco"), Some("filmMaker"));
    r.e.set_live(true);
    r.tick(0);
    r.e.set_front(r.at(10_000), Some(NETFLIX.into()));
    r.tick(10_000);
    r.echo(10_020);
    r.e.picture(r.at(10_100), Context { mode: "filmMaker".into(), input: "hdmi2".into(), range: "sdr".into() });
    r.e.set_front(r.at(10_200), Some(HOME.into()));
    r.tick(10_200);
    assert_eq!(r.writes(), ["filmMaker"], "an HDMI picture is LG's");
    r.e.picture(r.at(10_300), ctx("filmMaker"));
    r.tick(10_300);
    assert_eq!(r.writes(), ["filmMaker", "eco"], "asked for 0.1 s ago: not held to the 2 s between re-asserts");
}

#[test]
fn a_failed_write_is_tried_again_soon_and_the_third_failure_waits_a_minute() {
    let mut r = Rig::new("eco", Some("eco"), Some("filmMaker"));
    r.e.set_live(true);
    r.tick(0);
    r.tv.0.lock().fail_writes = 3;
    r.e.set_front(r.at(10_000), Some(NETFLIX.into()));
    let attempts = |r: &Rig| r.tv.0.lock().attempts;
    r.tick(10_000);
    r.tick(10_499);
    assert_eq!(attempts(&r), 1, "RETRY");
    r.tick(10_500);
    r.tick(11_499);
    assert_eq!(attempts(&r), 2, "twice RETRY");
    r.tick(11_500);
    r.tick(71_499);
    assert_eq!(attempts(&r), 3, "BACKOFF");
    assert!(r.e.status()["error"].is_string());
    r.tick(71_500);
    assert_eq!(r.writes(), ["filmMaker"]);
    assert!(r.e.status()["error"].is_null());
}

#[test]
fn another_app_after_a_video_app_still_waits_the_full_stop() {
    let mut r = Rig::new("eco", Some("eco"), Some("filmMaker"));
    r.tick(0);
    r.e.set_front(r.at(10_000), Some(NETFLIX.into()));
    r.tick(11_000);
    r.echo(11_100);
    r.e.set_front(r.at(20_000), Some("com.example.settings".into()));
    r.tick(22_999);
    assert_eq!(r.writes(), ["filmMaker"], "under STOP");
    r.tick(23_000);
    assert_eq!(r.writes(), ["filmMaker", "eco"]);
}

#[test]
fn home_after_another_app_takes_the_ui_slot_without_waiting_for_stop() {
    let mut r = Rig::new("eco", Some("eco"), Some("filmMaker"));
    r.tick(0);
    r.e.set_front(r.at(10_000), Some(NETFLIX.into()));
    r.tick(11_000);
    r.echo(11_100);
    r.e.set_front(r.at(20_000), Some("com.example.settings".into()));
    r.e.set_front(r.at(22_000), Some(HOME.into()));
    r.tick(22_000);
    assert_eq!(r.writes(), ["filmMaker", "eco"]);
}

#[test]
fn other_apps_still_switch_on_full_screen_video() {
    let mut r = Rig::new("eco", Some("eco"), Some("filmMaker"));
    r.tick(0);
    r.e.set_front(r.at(1_000), Some("com.example.player".into()));
    r.e.video(r.at(10_000), film("com.example.player"));
    r.tick(11_900);
    assert!(r.writes().is_empty());
    r.tick(12_000);
    assert_eq!(r.writes(), ["filmMaker"]);
}

#[test]
fn a_game_never_switches() {
    let mut r = Rig::new("eco", Some("eco"), Some("filmMaker"));
    r.tick(0);
    let game = crate::app_priority::game::GAMES[0];
    r.e.set_game(true);
    r.e.set_front(r.at(1_000), Some(game.into()));
    r.e.video(r.at(2_000), film(game));
    r.tick(10_000);
    assert!(r.writes().is_empty());
    // not even when the owner lists it
    r.e.set_video_apps(r.at(11_000), vec![game.into()], vec![]);
    r.tick(20_000);
    assert!(r.writes().is_empty());
    assert_eq!(r.e.status()["front"]["video"], false);
    r.e.set_front(r.at(21_000), Some(NETFLIX.into()));
    r.tick(30_000);
    assert!(r.writes().is_empty(), "game mode holds the picture");
}

#[test]
fn the_owner_adds_and_removes_video_apps() {
    let mut r = Rig::new("eco", Some("eco"), Some("filmMaker"));
    r.tick(0);
    r.e.set_video_apps(r.at(500), vec!["com.example.player".into()], vec![NETFLIX.into()]);
    r.e.set_front(r.at(1_000), Some(NETFLIX.into()));
    r.tick(10_000);
    assert!(r.writes().is_empty(), "removed");
    r.e.set_front(r.at(11_000), Some("com.example.player".into()));
    r.tick(12_000);
    assert_eq!(r.writes(), ["filmMaker"], "added");
    // LumaTV's own apps cannot be listed
    r.e.set_video_apps(r.at(13_000), vec![HOME.into()], vec![]);
    assert_eq!(r.e.status()["front"]["video"], false);
}

#[test]
fn theme_json_lists_video_apps_per_profile() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("theme.json");
    std::fs::write(&file, r#"{"apps": {"video": {"add": ["a.b", 7], "remove": ["netflix"]}}, "system": {"separatePicture": false}}"#).unwrap();
    let t = Theme::read(&file);
    assert_eq!((t.video_add, t.video_remove, t.separate), (vec!["a.b".to_owned()], vec!["netflix".to_owned()], false));
    let t = Theme::read(&dir.path().join("none.json"));
    assert!(t.separate && t.video_add.is_empty() && t.video_remove.is_empty());
}

#[test]
fn a_film_scaled_to_fit_is_full_screen_at_any_aspect_ratio() {
    let full = |x: u64, y: u64, w: u64, h: u64| {
        let reply = json!({"video": [{"sink": "MAIN", "connected": true, "muted": false, "appId": "com.example.player", "fullScreen": false,
            "displayOutput": {"x": x, "y": y, "width": w, "height": h}, "videoInfo": {"hdrType": "none"}}]});
        Video::parse(&reply).unwrap().unwrap().full
    };
    assert!(full(480, 0, 2880, 2160), "4:3 pillarboxed");
    assert!(full(0, 276, 3840, 1607), "2.39:1 letterboxed");
    assert!(full(0, 120, 3840, 1920), "2:1 as the set reported it");
    assert!(full(1312, 0, 1215, 2160), "portrait");
    assert!(!full(0, 0, 3840, 1000), "a billboard across the top");
    assert!(!full(1420, 580, 1000, 1000), "a small preview in the middle");
    assert!(!full(0, 880, 3840, 400), "a thin strip in the middle");
    assert!(!full(2560, 1440, 1280, 720), "a corner");
    assert!(!full(24, 546, 1888, 1062), "half of a side-by-side");
    assert!(!full(0, 0, 0, 0), "nothing reported");
    let flagged = json!({"video": [{"sink": "MAIN", "connected": true, "muted": false, "appId": "x", "fullScreen": true, "displayOutput": {}}]});
    assert!(Video::parse(&flagged).unwrap().unwrap().full, "LG's own word counts");
}
