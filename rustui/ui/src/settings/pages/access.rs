//! Locks, and System's children for seeing and hearing (`settings/PageAudioGuide.qml`, `PageAudioOptions.qml`, `PageEmergency.qml`,
//! `PageCaptions.qml`): each of those rows is LG's own key with the TV's own list, in LG's names; a row the TV does not answer or hides is
//! left out, as in LG's screen. The NEXTGEN TV rows wait for the ATSC 3.0 tuner.
//!
//! Locks are LumaTV's own, on the owner's profile PIN (`helper/app/src/profiles/locks.rs`), not LG's lock switches: any app can turn those
//! off without the PIN. The page says what a lock covers; a change is sent with the owner's PIN, which the helper checks, and the helper
//! refuses it from anyone but the owner. The rows are locked here too, with the owner's name, so nothing is offered that would be refused.

use super::util::{atsc3, atsc3_read, inputs, inputs_read};
use crate::settings::ctx::{Ctx, Spec};
use crate::settings::names;
use crate::settings::page::{Page, Read};
use crate::settings::row::{Arg, Op, PageArg, Row};
use serde_json::{Value, json};
use std::rc::Rc;

fn child(id: &'static str, title: &'static str, icon: &'static str) -> Page {
    Page::new(id, title, icon).parent("system").hidden_from_search()
}

// ------------------------------------------------------------------------------------------------------------------------- Locks

/// The ages an age lock offers: apps rated above the chosen one ask for the PIN.
const AGES: [u8; 3] = [7, 12, 16];

pub fn locked_apps() -> Page {
    Page::new("locks-apps", "Locked apps", "layout-grid").parent("profiles").hidden_from_search().reads(apps_reads).rows(apps_rows)
}

pub fn locked_inputs() -> Page {
    Page::new("locks-inputs", "Locked inputs", "cable").parent("profiles").hidden_from_search().reads(inputs_reads).rows(inputs_rows)
}

fn apps_reads(_: &Ctx) -> Vec<Read> {
    vec![Read::Apps]
}

fn inputs_reads(_: &Ctx) -> Vec<Read> {
    vec![inputs_read()]
}

fn locks<'a>(c: &'a Ctx) -> Option<&'a Value> {
    c.helper("profiles").and_then(|t| t.get("locks"))
}

fn named(c: &Ctx, key: &str) -> Vec<String> {
    locks(c).and_then(|l| l.get(key)).and_then(Value::as_array).map(|l| l.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default()
}

fn owner_has_pin(c: &Ctx) -> bool {
    let Some(t) = c.helper("profiles") else { return false };
    let owner = t.get("owner").and_then(Value::as_str).unwrap_or("");
    t.get("profiles").and_then(Value::as_array).is_some_and(|l| l.iter().any(|p| p.get("id").and_then(Value::as_str) == Some(owner) && p.get("locked").and_then(Value::as_bool) == Some(true)))
}

/// The change, with the owner's PIN asked for and sent along; a PIN that is not four digits sends nothing.
fn with_pin(change: Value) -> Vec<Op> {
    vec![Op::Entry {
        prompt: "Owner's PIN".into(),
        text: String::new(),
        secret: true,
        purpose: crate::panels::ime::PURPOSE_DIGITS,
        then: Rc::new(move |pin| {
            if pin.len() != 4 || !pin.bytes().all(|b| b.is_ascii_digit()) {
                return Vec::new();
            }
            let mut body = change.clone();
            body["pin"] = json!(pin);
            vec![Op::Send { name: None, method: "POST", path: "/v1/profiles/locks".into(), body: Some(body) }]
        }),
    }]
}

/// The Locks tab: what a lock covers, the age limit, and the two lists.
pub fn lock_rows(c: &Ctx, tab: usize) -> Vec<Row> {
    let mut rows = vec![Row::note("A lock asks for the owner's PIN before an app or an input opens, wherever LumaTV opens it. It covers apps by age, apps by name and inputs. LG's own lock switches are not used: any app can turn those off without the PIN.", tab)];
    if locks(c).is_none() {
        rows.push(Row::empty("Not available", if c.topics.helper_up { "Reading the locks" } else { "The helper is not answering" }, "lock", tab));
        return rows;
    }
    let ready = owner_has_pin(c);
    if !ready {
        let owner = c.helper("profiles").and_then(|t| t.get("owner")).and_then(Value::as_str).unwrap_or("").to_string();
        rows.push(Row::link("locks:pin").tab(tab).icon("lock").label("Set the owner's PIN first").help("Locks use the owner's PIN. It is set on the owner's profile.").does(vec![Op::Open { page: "profile".into(), arg: PageArg::Json(json!({"id": owner})) }]));
    }
    let max_age = locks(c).and_then(|l| l.get("maxAge")).and_then(Value::as_u64);
    let at = match max_age {
        None => Some(0),
        Some(a) => AGES.iter().position(|x| u64::from(*x) == a).map(|i| i + 1),
    };
    let mut labels = vec!["Off".to_string()];
    labels.extend(AGES.iter().map(|a| a.to_string()));
    let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
    let mut age = Row::seg("locks:age", &labels)
        .tab(tab)
        .icon("user")
        .label("Age limit")
        .help("Apps rated above this age ask for the PIN. An app with no rating counts as 18. LumaTV and the TV's own apps are never locked.")
        .index(at)
        .admin()
        .enabled(ready);
    age.act = Some(Rc::new(|a| match a {
        Arg::Index(0) => with_pin(json!({"maxAge": null})),
        Arg::Index(i) if i <= AGES.len() => with_pin(json!({"maxAge": AGES[i - 1]})),
        _ => Vec::new(),
    }));
    rows.push(age);
    let count = |n: usize| if n == 0 { "None".to_string() } else { n.to_string() };
    rows.push(Row::link("locks:apps").tab(tab).icon("layout-grid").label("Locked apps").value(&count(named(c, "apps").len())).admin().enabled(ready).does(vec![Op::Open { page: "locks-apps".into(), arg: PageArg::None }]));
    rows.push(Row::link("locks:inputs").tab(tab).icon("cable").label("Locked inputs").value(&count(named(c, "inputs").len())).admin().enabled(ready).does(vec![Op::Open { page: "locks-inputs".into(), arg: PageArg::None }]));
    rows
}

/// One switch per thing a lock can name: pressing it asks for the PIN and sends the whole list with or without the id.
fn list_rows(c: &Ctx, key: &'static str, things: Vec<(String, String)>, empty: &str) -> Vec<Row> {
    let have = named(c, key);
    if things.is_empty() {
        return vec![Row::empty("Nothing to show", empty, "lock", 0)];
    }
    things
        .into_iter()
        .map(|(id, title)| {
            let list = have.clone();
            let this = id.clone();
            Row::toggle(&format!("lock:{key}:{id}")).icon("lock").label(&title).on(have.contains(&id)).admin().act(move |a| match a {
                Arg::Toggle(v) => {
                    let mut next: Vec<String> = list.iter().filter(|x| **x != this).cloned().collect();
                    if v {
                        next.push(this.clone());
                    }
                    with_pin(json!({ key: next }))
                }
                _ => Vec::new(),
            })
        })
        .collect()
}

fn apps_rows(c: &Ctx) -> Vec<Row> {
    let mut apps: Vec<(String, String)> = c.apps.launchable().into_iter().filter(|(id, _)| id != "org.nphil.lumatv" && id != "com.webos.app.home").collect();
    apps.sort_by_cached_key(|(id, t)| (t.to_lowercase(), id.clone()));
    let mut rows = vec![Row::note("These ask for the PIN whatever their age. Apps over the age limit ask for it too.", 0)];
    rows.extend(list_rows(c, "apps", apps, "The TV has not listed its apps yet."));
    rows
}

fn inputs_rows(c: &Ctx) -> Vec<Row> {
    let things: Vec<(String, String)> = inputs(c).list().iter().map(|e| (e.app_id.clone(), if e.label.is_empty() { e.name.clone() } else { e.label.clone() })).collect();
    list_rows(c, "inputs", things, "The TV has not listed its inputs yet.")
}

// ------------------------------------------------------------------------------------------------------------ Audio Guidance

pub fn audio_guide() -> Page {
    child("audioguide", "Audio Guidance", "audio-lines").reads(audio_guide_reads).rows(audio_guide_rows)
}

fn audio_guide_reads(_: &Ctx) -> Vec<Read> {
    vec![Read::lg("option", &["audioGuidance", "audioGuidanceSpeed", "audioGuidanceVolume", "audioGuidancePitch"])]
}

fn audio_guide_rows(c: &Ctx) -> Vec<Row> {
    let on = c.lg.is("option.audioGuidance", "on");
    let voice = |ds: &str, icon: &str, label: &str, table: names::Table| {
        let mut r = c.choice(Spec::new(ds).icon(icon).label(label).names(table));
        r.enabled = on && c.lg.usable(ds);
        r.detail = if on { String::new() } else { "Turn it on first".into() };
        r
    };
    vec![
        c.toggle(Spec::new("option.audioGuidance").icon("audio-lines").label("Audio Guidance")),
        voice("option.audioGuidanceSpeed", "gauge", "Speed", names::SLOW_TO_FAST),
        voice("option.audioGuidanceVolume", "volume-2", "Volume", names::LOW_TO_HIGH),
        voice("option.audioGuidancePitch", "audio-waveform", "Pitch", names::LOW_TO_HIGH),
    ]
}

// ------------------------------------------------------------------------------------------------------------ Audio options

pub fn audio_options() -> Page {
    child("audiooptions", "Audio options", "headphones").reads(audio_options_reads).rows(audio_options_rows)
}

fn audio_options_reads(_: &Ctx) -> Vec<Read> {
    vec![
        Read::lg("sound", &["audioDescription", "audioDescriptionVolume", "audioDescriptionAtsc30", "visualImpaired", "dialogEnhancementAtsc30", "dialogEnhancementVolumeAtsc30", "hearingAid", "tvPowerSound"]),
        Read::lg("option", &["supplementaryAudio", "additionalAudioSelection"]),
        Read::lg("other", &["autoSLZoomWithObjectDetection"]),
        atsc3_read(),
    ]
}

fn audio_options_rows(c: &Ctx) -> Vec<Row> {
    let describing = c.lg.is("sound.audioDescription", "on");
    let amplifying = c.lg.is("sound.dialogEnhancementAtsc30", "on");
    let nextgen = |mut r: Row, ds: &str| {
        r.visible = atsc3(c) && c.lg.shown(ds);
        r
    };
    let mut desc_vol = c.slider(Spec::new("sound.audioDescriptionVolume").icon("volume-2").label("Description Volume").range(-15.0, 15.0, 1.0).lg_shown());
    desc_vol.enabled = describing && c.lg.usable("sound.audioDescriptionVolume");
    desc_vol.detail = if describing { String::new() } else { "Turn Audio Description on".into() };
    let mut gain = nextgen(c.slider(Spec::new("sound.dialogEnhancementVolumeAtsc30").icon("sliders-horizontal").label("Gain Level").range(0.0, 12.0, 1.0).unit(" dB")), "sound.dialogEnhancementVolumeAtsc30");
    gain.enabled = amplifying && c.lg.usable("sound.dialogEnhancementVolumeAtsc30");
    gain.detail = if amplifying { String::new() } else { "Turn Amplify Dialogue on".into() };
    vec![
        c.toggle(Spec::new("sound.visualImpaired").icon("eye").label("Video Description").lg_shown()),
        nextgen(c.toggle(Spec::new("sound.audioDescriptionAtsc30").icon("audio-lines").label("NEXTGEN TV Description")), "sound.audioDescriptionAtsc30"),
        c.choice(Spec::new("option.supplementaryAudio").icon("audio-lines").label("Audio Type").names(names::SUPPLEMENTARY_AUDIO)),
        c.choice(Spec::new("option.additionalAudioSelection").icon("audio-waveform").label("Additional Audio").names(names::ADDITIONAL_AUDIO_SELECTION)),
        desc_vol,
        nextgen(c.toggle(Spec::new("sound.dialogEnhancementAtsc30").icon("mic").label("Amplify Dialogue")), "sound.dialogEnhancementAtsc30"),
        gain,
        c.choice(Spec::new("sound.hearingAid").icon("headphones").label("Hearing Aid").names(names::HEARING_AID)),
        c.toggle(Spec::new("other.autoSLZoomWithObjectDetection").icon("scan-eye").label("Sign Language Zoom").lg_shown()),
        c.toggle(Spec::new("sound.tvPowerSound").icon("bell").label("Device Power Sound").lg_shown()),
    ]
}

// ------------------------------------------------------------------------------------------------------------ Emergency

pub fn emergency() -> Page {
    child("emergency", "Emergency Information", "octagon-alert").reads(emergency_reads).rows(emergency_rows)
}

fn emergency_reads(_: &Ctx) -> Vec<Read> {
    vec![Read::lg("option", &["emergencyInformationAtsc30", "emergencyInformationLanguageAtsc30"])]
}

fn emergency_rows(c: &Ctx) -> Vec<Row> {
    vec![
        c.toggle(Spec::new("option.emergencyInformationAtsc30").tab(0).icon("octagon-alert").label("Enable the function").help("When an emergency occurs, the TV shows the alert and speaks it.").lg_shown()),
        c.choice(Spec::new("option.emergencyInformationLanguageAtsc30").tab(0).icon("languages").label("Audio Language").names(names::DIGITAL_PLUS_CAPTION).help("The language of the spoken alert.")),
    ]
}

// ------------------------------------------------------------------------------------------------------------ Closed Caption

pub fn captions() -> Page {
    child("captions", "Closed Caption", "type").tabs(&["Captions", "Text", "Background", "Subtitles"]).reads(captions_reads).rows(captions_rows)
}

fn captions_reads(_: &Ctx) -> Vec<Read> {
    vec![
        Read::lg(
            "caption",
            &[
                "captionEnable",
                "captionAnalog",
                "captionDigital",
                "digitalPlusCaptionLanguage",
                "captionStyle",
                "captionSize",
                "captionFont",
                "captionTextColor",
                "captionTextOpacity",
                "captionBgColor",
                "captionBgOpacity",
                "captionEdgeType",
                "captionEdgeColor",
                "captionWindowColor",
                "captionWindowOpacity",
                "captionDigitalPosOption",
                "hardOfHearing",
                "aiCaptionEnable",
            ],
        ),
        Read::lg("option", &["subtitleLanguageFirst", "subtitleLanguageSecond"]),
        atsc3_read(),
    ]
}

/// A look row answers only while the style is Custom, as in LG's own screen.
fn look(c: &Ctx, mut r: Row) -> Row {
    let custom = c.lg.is("caption.captionStyle", "manual");
    r.enabled = r.enabled && custom;
    r.detail = if custom { r.detail } else { "Set Style to Custom".into() };
    r
}

fn captions_rows(c: &Ctx) -> Vec<Row> {
    let pick = |ds: &str, tab: usize, icon: &str, label: &str, table: names::Table| look(c, c.choice(Spec::new(ds).tab(tab).icon(icon).label(label).names(table)));
    let seg = |ds: &str, tab: usize, icon: &str, label: &str, options: &[&str], values: &[&str]| look(c, c.seg(Spec::new(ds).tab(tab).icon(icon).label(label).options(options).values(values).lg_shown()));
    let opacity = ["Flash", "Translucent", "Transparent", "Solid"];
    let opacity_values = ["flash", "translucent", "transparent", "solid"];
    let mut nextgen = c.choice(Spec::new("caption.digitalPlusCaptionLanguage").tab(0).icon("languages").label("NEXTGEN TV Mode").names(names::DIGITAL_PLUS_CAPTION));
    nextgen.visible = atsc3(c) && c.lg.shown("caption.digitalPlusCaptionLanguage");
    vec![
        c.toggle(Spec::new("caption.captionEnable").tab(0).icon("type").label("Closed Caption")),
        c.choice(Spec::new("caption.captionAnalog").tab(0).icon("tv").label("Analog Mode").names(names::CAPTION_ANALOG)),
        c.choice(Spec::new("caption.captionDigital").tab(0).icon("monitor").label("Digital Mode").names(names::CAPTION_DIGITAL)),
        nextgen,
        c.choice(Spec::new("caption.captionDigitalPosOption").tab(0).icon("layout-grid").label("Position Settings").names(names::CAPTION_POS_OPTION).values(&["auto", "autoAi", "splitDown16_9", "splitUp16_9"])),
        c.seg(Spec::new("caption.captionStyle").tab(0).icon("paintbrush").label("Style").options(&["Set by program", "Custom"]).values(&["auto", "manual"]).lg_shown()),
        c.toggle(Spec::new("caption.hardOfHearing").tab(0).icon("volume-1").label("Hard of Hearing").lg_shown()),
        c.toggle(Spec::new("caption.aiCaptionEnable").tab(0).icon("sparkles").label("AI Caption").lg_shown()),
        seg("caption.captionSize", 1, "type", "Size", &["Small", "Standard", "Large"], &["small", "standard", "large"]),
        pick("caption.captionFont", 1, "type", "Font", names::CAPTION_FONT),
        pick("caption.captionTextColor", 1, "palette", "Text Color", names::CAPTION_COLOR),
        seg("caption.captionTextOpacity", 1, "blend", "Text Opacity", &opacity, &opacity_values),
        pick("caption.captionEdgeType", 1, "square", "Edge Type", names::CAPTION_EDGE_TYPE),
        pick("caption.captionEdgeColor", 1, "palette", "Edge Color", names::CAPTION_COLOR),
        pick("caption.captionBgColor", 2, "palette", "BG Color", names::CAPTION_COLOR),
        seg("caption.captionBgOpacity", 2, "blend", "BG Opacity", &opacity, &opacity_values),
        pick("caption.captionWindowColor", 2, "palette", "Window Color", names::CAPTION_COLOR),
        seg("caption.captionWindowOpacity", 2, "blend", "Window Opacity", &["Translucent", "Transparent", "Solid"], &["translucent", "transparent", "solid"]),
        c.choice(Spec::new("option.subtitleLanguageFirst").tab(3).icon("languages").label("Subtitle First Choice").names(names::DIGITAL_PLUS_CAPTION)),
        c.choice(Spec::new("option.subtitleLanguageSecond").tab(3).icon("languages").label("Subtitle Second Choice").names(names::DIGITAL_PLUS_CAPTION)),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::ctx::fixtures::{World, lg_with};
    use serde_json::json;

    fn by_id<'a>(rows: &'a [Row], id: &str) -> &'a Row {
        rows.iter().find(|r| r.id == id).unwrap_or_else(|| panic!("no row {id} in {:?}", rows.iter().map(|r| &r.id).collect::<Vec<_>>()))
    }

    fn people(pin: bool, locks: serde_json::Value) -> World {
        let mut w = World::new(lg_with(&[], &[]));
        w.topics.helper_up = true;
        w.topics.set_helper("profiles", json!({"ready": true, "active": "nitin", "owner": "nitin", "canAdmin": true, "locks": locks, "profiles": [{"id": "nitin", "name": "Nitin", "owner": true, "locked": pin}]}));
        w
    }

    /// What pressing a row sends once the PIN is typed.
    fn sent(ops: Vec<Op>, pin: &str) -> serde_json::Value {
        let [Op::Entry { secret: true, then, .. }] = &ops[..] else { panic!("a PIN is asked for: {ops:?}") };
        match &then(pin.to_string())[..] {
            [Op::Send { method: "POST", path, body: Some(b), .. }] if path == "/v1/profiles/locks" => b.clone(),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_lock_change_asks_for_the_owners_pin_and_sends_it_with_the_change_and_waits_for_the_pin_to_exist() {
        let w = people(true, json!({"maxAge": 12, "apps": ["netflix"], "inputs": []}));
        let r = lock_rows(&w.ctx(), 4);
        assert!(r[0].text.contains("LG's own lock switches are not used"), "the page says what a lock covers");
        let age = by_id(&r, "locks:age");
        assert_eq!((age.index, age.admin, age.enabled), (Some(2), true, true));
        assert_eq!(sent((age.act.as_ref().unwrap())(Arg::Index(3)), "2468"), json!({"maxAge": 16, "pin": "2468"}));
        assert_eq!(sent((age.act.as_ref().unwrap())(Arg::Index(0)), "2468"), json!({"maxAge": null, "pin": "2468"}));
        let none = (age.act.as_ref().unwrap())(Arg::Index(1));
        let [Op::Entry { then, .. }] = &none[..] else { panic!() };
        assert!(then("12".into()).is_empty() && then("abcd".into()).is_empty(), "a PIN that is not four digits sends nothing");
        assert_eq!(by_id(&r, "locks:apps").value, "1");
        let nobody = people(false, json!({"apps": [], "inputs": []}));
        let r = lock_rows(&nobody.ctx(), 4);
        assert!(by_id(&r, "locks:pin").visible && !by_id(&r, "locks:age").enabled && !by_id(&r, "locks:apps").enabled, "no lock before the owner has a PIN");
    }

    #[test]
    fn the_locked_apps_page_lists_the_tvs_apps_never_lumatv_and_sends_the_whole_list() {
        let mut w = people(true, json!({"apps": ["netflix"], "inputs": []}));
        w.apps.update(&crate::kit::screen::Input::Luna {
            tag: 0,
            payload: json!({"launchPoints": [{"id": "netflix", "title": "Netflix"}, {"id": "plex", "title": "Plex"}, {"id": "org.nphil.lumatv", "title": "LumaTV"}]}),
        });
        let r = apps_rows(&w.ctx());
        let toggles: Vec<&Row> = r.iter().filter(|x| x.kind == crate::settings::row::Kind::Toggle).collect();
        assert_eq!(toggles.iter().map(|x| (x.label.as_str(), x.on)).collect::<Vec<_>>(), [("Netflix", true), ("Plex", false)]);
        let add = (toggles[1].act.as_ref().unwrap())(Arg::Toggle(true));
        assert_eq!(sent(add, "2468"), json!({"apps": ["netflix", "plex"], "pin": "2468"}));
        let off = (toggles[0].act.as_ref().unwrap())(Arg::Toggle(false));
        assert_eq!(sent(off, "2468"), json!({"apps": [], "pin": "2468"}));
    }

    #[test]
    fn the_voice_rows_wait_for_the_guidance() {
        let mut w = World::new(lg_with(&[("option", json!({"settings": {"audioGuidance": "off", "audioGuidanceSpeed": "medium", "audioGuidanceVolume": "high", "audioGuidancePitch": "low"}}))], &[]));
        let r = audio_guide_rows(&w.ctx());
        assert!(!by_id(&r, "option.audioGuidanceSpeed").enabled && by_id(&r, "option.audioGuidanceSpeed").detail == "Turn it on first");
        assert_eq!(by_id(&r, "option.audioGuidanceSpeed").value, "Medium");
        w.lg.learn("option", &json!({"settings": {"audioGuidance": "on"}}));
        assert!(by_id(&audio_guide_rows(&w.ctx()), "option.audioGuidanceVolume").enabled);
    }

    #[test]
    fn captions_look_rows_answer_only_while_the_style_is_custom_and_nextgen_waits_for_the_tuner() {
        let mut w = World::new(lg_with(&[("caption", json!({"settings": {"captionEnable": "on", "captionStyle": "auto", "captionSize": "standard", "captionFont": "default", "digitalPlusCaptionLanguage": "eng"}}))], &[]));
        let r = captions_rows(&w.ctx());
        assert_eq!(r.iter().map(|x| x.tab).max(), Some(3));
        assert!(!by_id(&r, "caption.captionSize").enabled && by_id(&r, "caption.captionSize").detail == "Set Style to Custom");
        assert!(by_id(&r, "caption.captionEnable").enabled, "the switches of the first tab always answer");
        assert!(!by_id(&r, "caption.digitalPlusCaptionLanguage").visible);
        w.lg.learn("caption", &json!({"settings": {"captionStyle": "manual"}}));
        assert!(by_id(&captions_rows(&w.ctx()), "caption.captionSize").enabled);
        assert_eq!(by_id(&r, "caption.captionAnalog").label, "Analog Mode");
    }

    #[test]
    fn the_audio_options_leave_out_what_the_tv_hides_and_the_tuner_rows_wait_for_the_tuner() {
        let w = World::new(lg_with(&[("sound", json!({"settings": {"audioDescription": "on", "audioDescriptionVolume": 3, "visualImpaired": "off", "tvPowerSound": "on", "hearingAid": "off"}}))], &[]));
        let r = audio_options_rows(&w.ctx());
        assert!(by_id(&r, "sound.audioDescriptionVolume").enabled, "description is on");
        assert!(!by_id(&r, "sound.dialogEnhancementVolumeAtsc30").visible && !by_id(&r, "sound.audioDescriptionAtsc30").visible);
        assert_eq!(by_id(&r, "sound.hearingAid").value, "Off");
    }
}
