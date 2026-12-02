# LumaTV implementation plan

LumaTV (formerly LumaShell, LumaGlass) replaces every visible part of the LG
C4's interface with surfaces in the Lucent design language, while webOS keeps
providing tuning, inputs, playback and settings. The current Home is the
visual reference. Nothing is written to `/usr`; each surface is switched on
through a reversible hook and falls back to LG's own on failure.

Design language: `skill://design-language` (Lucent v2, TV profile). Surface
inventory snapshot of the firmware: `/data/home/lgtv/uiinv`.

## Status

Kept current with every change to this plan. Building is under way (Nitin said go,
2026-10-24).

Current direction (2026-10-29): every LumaTV screen moves to the 64-bit Rust shell; no
new QML. Each kind remains opt-in until it reaches parity and passes on the TV twice.
Every screen has a Rust kind; Home, the panels and Settings ran on the set in round 18.
LumaTV's compositor is live persistently since round 18c (2026-10-29), LG's as the fallback.
Current recovery points and ownership are in `docs/HANDOFF.md` and the dated worker notes.

Done since round 18 (recorded in `CHANGELOG.md`): the second video window (SUB0) for
camera pop-ups and the Cameras full view over apps, camera pop-ups (SUB0 over apps, CPU
texture over Home), the weather redesign (moving sky, ten days, full-screen radar), On Home
smart home tiles (locks unlock only at the remote), and Marquee 0.9.3 subtitles.

Open: an unexplained reboot during the camera full view over YouTube (round 26; pop-ups
are off until it is understood); HDMI picture-in-picture on SUB0.

Completed after the wake fix (owner priority, 2026-10-31):
the existing custom keyboard passed actual-TV checks in Marquee’s Bazarr address
and API-key fields and in LG Search. Keyboard luma remains enabled. Both
keyboard tasks are complete; FPS and latency were not benchmarked.



UI backlog (2026-10-31): the approved compact toast, single-toast replacement,
transient-notification separation and original audio-format glyph layout are
implemented and host-native tested, but not installed or accepted on the TV.
Toast placement remains adjustable under Settings > Home & look > Layout of
pop-ups; no separate padding control was added. Details and evidence are in
`docs/research/rust-shell-core-result.md`.

Foreground Marquee pacing: the narrow automatic 120 policy is built, host-verified and independently reviewed, but not installed or accepted on the TV. Separate owner authorization for compositor/platform maintenance is required before the TV policy gate and six-second Marquee UI recheck. Manual numeric refresh remains pinned until `ctl refresh auto`; the startup Home base defaults to 60. LG owns panel cadence; the compositor setting does not force a 120 Hz panel.

R2 request179715b6-e14a-4347-af5f-08b3ccfbcb0b was approved then failed pre-mutation, changefb6f79b1-4d44-46d0-8e1b-637f70652148; original permission consumed. TV lease remains RELEASED for human use. The parent’s unused corrected-request permission is caller-owned, nontransferable and does not automatically cover R4. No request, TV action or installation here.

Native screensaver activation (2026-11-02): core `bc5a069b` installed; automatic approximately180-second LG clock over idle Marquee’s profile screen, stable visibility, ordinary-key return and final Active Standby/owned release accepted. Actual images and receipt: `/data/home/tmp/lumatv-saver-idle-20261102/wake/visual-final/`. Home180-second/key dismissal had prior TV acceptance. UI0a/helper94/SM and protected integrations preserved; no app or receiver change. Earlier594/2904/7351 attempts are partial, not the final baseline. Broader paused/playing/all-app and resource audit remains the separate follow-up below.

Screensaver follow-up (2026-11-02): properly vet the complete automatic-activation fix and assess improvements across idle detection, paused/playing apps, wake/standby, failure recovery and resource use. This covers the whole fix, not only the timer. Preserve LG media vetoes rather than registering a blanket app-level refusal. Two unrelated old native host checks also need maintenance: Home topic whole-payload equality and the retired LG Settings fallback expectation; their failures were not treated as saver regressions.

Dispatcher recognition and single-pin R3 review remain complete; frozen R3 rejects the captured native LG argv/LD settings and retained HDMI2 resources despite matching6 dispatch/35 renderer references. Direct Fix it offline authorized separate R4 only: local review, real-capture guard checks and pinned-loader emulation passed; R4 receipt/pins are in HANDOFF.md. New runtime preload/identity evidence and actual-TV acceptance remain unobserved. Occupied background HDMI may be interrupted and cannot be called idle. R2/R3 and renderer/R8 payloads remain unchanged; no enclosing wake-maintenance replay.


Display hardware work follows `docs/research/display-chip-direct.md`: use measured
driver-exposed paths before raw-register experiments. The OSD0_1 AFBC probe showed no
extra layer; the linear rerun needs Nitin present. Strongest-role investigation resumes
from its saved evidence, not from repeated collection.

Recovery after the quota interruption (2026-10-25): a review of the fallback
model's commits (94cb377..76e470b) found overstated claims, corrected here and in
`docs/HANDOFF.md`. The recovered scenes load in the QML host without warnings,
but the scene tool wrote no renders (its snap step was lost), so no dark/light
screenshot backs them yet. The context menu, confirmation and on-screen remote
are built but nothing opens them on the set; search, voice bar, apps grid,
banner and drawer are not instantiated. The engine-in-compositor bridge draws
into the compositor's pages on the host (41c6e83); not on the TV.

- Done in phase 1, surfaces (2026-10-25, `docs/research/surfaces-p1-result.md`):
  fail-open key filter with press and release paired, OK acting on release,
  the focus rule (the highlight at once, the lift after 150 ms of rest);
  the wallpaper tint sampler (32x18, 8 levels a channel) feeding the accent
  and tint tokens; one token source (`theme.json`, merged over the shipped file,
  resolved by `tools/tokens.py` for the web CSS, Quick Settings and QML elsewhere);
  Manrope as the one typeface in QML, the web theme and Quick Settings; the
  component kit (`payload/compositor/lumatv/kit`) and its gallery; resident Quick
  Settings; the Home stub (`docs/research/homestub-result.md`); the disk cache and
  the other compositor env settings.
- Done in phase 2 of the surfaces work (`docs/research/surfaces-p2-result.md`):
  the startup warm-up (`Warmup.qml`, `kit/Warm.qml`); the per-surface frame gate and
  the startup A/B in `docs/research/perf` (`gate.py`, `startup.py`, `preload_ab.py`);
  the offline QML host and its tests (`tests/qmlhost`); Home's weather and news
  drawn from the native helper (`kit/Helper.qml`, saved file first); the helper
  started, staged and stopped by `tools/lumatv` (`lumatv helper`); the preload
  trim (`lumatv preload on|off`); the power-on and power-off logo windows
  (`lumatv logo on|off`) with three options each (`docs/mocks/logo`); the registry
  of every switch and its way back (`lumatv surfaces`); the notification view,
  LG's own tree staged and patched on the set with LumaTV's own toast laid over
  it (`lumatv notifications on|off`, `tools/notification_patch.py`,
  `payload/notification`), seen offline through LG's real view
  (`tests/qmlhost/notify.py`); LumaTV's Settings as a layer of Home, from the
  gear: the shell, the Home & look page and the AI access page (`Settings.qml`,
  `settings/`), with the AI prompt (`AiPrompt.qml`) over Home, all run offline
  against a fake helper. On the set so far: the warm-up and the Home gate
  (slot 1); in slot 2 the helper's feeds on Home, the power-off logo, the patched
  alert and toast, and gate numbers for Quick Settings, the gallery, toast and
  alert. The preload trim showed no warm-start gain and was left off, which
  departs from the decision below: in standby on 2026-10-25 YouTube (58 MB),
  Prime Video (70 MB) and the browser (39 MB) were resident, with 341 MB of
  the system in swap. BootLogo, Settings, the AI
  page and the AI prompt have not run on the set.
- Done outside the surfaces: the native helper (`helper/`): the API, settings,
  feeds and receiver proven on the set (35 of 35 checks) and the AI-access (MCP)
  server too (42 of 42, two checks that touch the TV and the receiver skipped by
  design); the plugin broker on LumaShow's plugin API level 1 and the preload
  re-apply are built and host-tested, the broker not yet run on the set. The
  declutter tool (`tools/declutter.sh`, `docs/research/declutter-result.md`): the
  `lean` profile is applied and persisted on the set (nine groups: uploaders, ads,
  push, settings, apps, voice, connectivity, share, misc; `ai`, `livetv` and `cast`
  stay off), rebooted clean at 04:08 on 2026-10-25 and checked at 05:15: Netflix,
  YouTube, PlxNative, Apple TV (about 20 s), Crunchyroll and Prime Video launch;
  GeForce NOW, a web app, opens the browser as before; the receiver is connected on
  HDMI 2 with sound on `external_arc`; Home Assistant sees the TV. The 64-bit
  drawing path with its heap shim (`gfx64/`, proven on screen), and LumaTV's own
  compositor through C2 (an unmodified LG app maps and draws, pixel-exact
  imports), with C3 and C4 built offline and the first KMS window and bridge dry
  run run on the set (Track C below; `docs/research/compositor-c2-result.md`).
- Research done: full catalogue of LG's UI (`docs/SURFACES.md`, 178 rows),
  72 mockups in three batches (`docs/mocks/`), the shell architecture study
  (`docs/research/shell-architecture.md`), the performance study measured
  on the set (`docs/research/perf-tweaks.md`), the hardware census
  (`docs/research/hardware-census.md`; its ranked top five are under Hardware
  census below) and the LumaShow lessons (`docs/research/lumashow-lessons.md`). X1
  failed (LG's compositor holds 51.2 fps for a trivial client), X2 passed, X4
  partly captured.
- Decided 2026-10-24: LumaTV replaces LG's compositor, in stages (Phases,
  track C); since 2026-10-25 it goes live as soon as it passes the C4 gate.
- TV tests still open: X4 during PlxNative playback (Netflix done); the
  histogram probe (needs the `libvtcapture` histogram signatures first); the five
  census experiments, each its own slot; a TV smoke test of the plugin broker.
  Need Nitin present: keys from his universal remote once set up.
- Next: the slices in `docs/HANDOFF.md` (Resume here) finish phases 2-9 offline;
  TV slots run one at a time (memory, compositor trial, light-sync probe,
  compressed-RAM swap). Existing TV results remain in the dated worker notes; do
  not repeat completed slots from an older summary.

## Rules every surface meets

- The rule (Nitin, 2026-10-23): smooth 60 fps everywhere, no stutter. Every
  frame of every LumaTV surface lands on its 60 Hz deadline, at rest and in
  motion; the gate below is how it is checked, and nothing ships that misses
  it. Measured causes of today's misses (`docs/research/perf-tweaks.md`):
  Qt's fixed 5 ms update timer before every animated frame, the serial
  render loop, full-screen redraws for small changes, and memory pressure on
  Home return.
- Phase 1 performance work, by measured gain:
  1. `QT_QPA_UPDATE_IDLE_TIME=0` in the compositor env, beside the disk
     cache: dropped animation frames 8-9 % to 3.4-4 % on a D-pad sweep,
     46-67 % to 2.5-4 % opening Quick Settings, 12-29 % to 3-8 % closing.
  2. Wallpaper motion at 10 updates/s on one shared 100 ms clock with the
     second hand: idle GPU 30 % to 16.5 %, compositor CPU 10.3 % to 5.6 % of
     a core, idle drops 7-10 % to 2.5 %.
  3. Memory headroom before any memory tweak: the Home-return gaps (50-117
     ms, 250-920 ms after a 450 MB launch) are the compositor paging itself
     back in (1,000-4,600 major faults) and LG's memchute closing LG Home.
     The Home stub was measured on the set (2026-10-25): it frees 40-48 MB
     of RSS but does not move the gaps (worst gap after a 450 MB hog 100 and
     467 ms with the stub, 117 and 267 ms without; the stub's own page-ins
     show as verity reads), so the paging is the compositor's. The preload
     trim and the heap shim are what is left to try.
     Replacing memchute with foreground priority's engine: built (`lumatv mm on`, off by default), TV acceptance open (`docs/research/lg-memchute.md`).
  4. New surfaces gated at p90 render under 3 ms with no ShaderEffectSource
     rebuild on show (the third vblank on every Home return is the blur and
     icon rebuild).
  Measured with no effect, not used: GPU always-on, IRQ affinity,
  SCHED_FIFO, CPU pinning, the CPU governor (one frequency step), stopping
  LG daemons (all background work is about 25 % of one core and never in a
  gap). The threaded render loop gives a black screen on this set. CPU3
  hot-plug off is optional (idle drops 7-10 % to 3-7 %, costs idle power).
- Output: the UI is drawn at 1920x1080, 60 Hz, and LG's scaler fills the 4K
  panel. The graphics plane also lists a 3840x2160 mode, but a 4K UI is not
  planned:
  - Visible gain is nil at the viewing distance. On the 65-inch panel
    (1439 mm wide) a 1080p pixel is 0.75 mm, which at 3 m subtends 0.86
    arcminutes, already below the 1-arcminute limit of 20/20 vision; it
    only becomes visible closer than about 2.6 m.
  - Cost is four times the pixels: blur and composition scale with area,
    and one 4K buffer is 33 MB, so a triple-buffered UI (100 MB) does not
    fit in the 41-65 MB of contiguous memory free.
  - 120 Hz: the compositor paces its clients at 60 Hz (frame callbacks
    peaked at 60.8 fps in every probe), so the UI clock is 60 Hz; 120 Hz
    would also halve the frame budget to 8.3 ms. Video and games keep the
    panel's own 120 Hz modes.
- Built once and kept resident; an open shows the item and moves focus. A
  cold build freezes one frame for the whole build: Quick Settings 215-360 ms,
  the input picker 110-190 ms. Resident Quick Settings is fully open at
  170 ms with no frame over 20 ms.
- Shaders, Manrope at every size and weight in use, and icons are warmed at
  compositor start, so a first open never compiles or rasterises.
- Nothing is created per open; list rows are reused; no per-row shadows and
  no live blur. Glass over Home uses the cached wallpaper blur; over video it
  is tinted glass without blur.
- Restyles of LG QML in other processes and of web apps add no cost over what
  they replace: flat fills and the shared shader quad only.
- Gate before cutover, measured with the frame probe over Home and over
  video: no frame over 20 ms and no missed 60 Hz deadline while opening,
  navigating and closing; first frame within 50 ms of the key; fully open by
  180 ms; compositor RSS flat across 500 open/close cycles. A surface that
  fails stays on LG's version.
- One token source: `theme.json` feeds compositor QML directly, QML in other
  processes through a file import, and web apps through generated CSS. One
  typeface: Manrope (the web theme's Inter is replaced).

## Hooks

| Hook | Mechanism | Used for |
|---|---|---|
| System UI redirect | configd `com.webos.surfacemanager.systemUIManager` `appinfo[].main` | Quick panel, input picker, context menu, on-screen remote, boot and power-off logos, nudges |
| View swap | `sysuicompmgr/changeSystemUIView {viewName, viewSource}`; falls back to LG's on load error | Toasts, alerts, PIN prompt, input popups (`notificationView`) |
| Shadow module | `QML2_IMPORT_PATH=/var/lib/lumaglass/qml` first | LG's volume popup (kept from opening), launch splash, spinners, recents, window decorations |
| Overlay mount | lowerdir = LG's app dir, upperdir under `/var/lib/lumaglass` | Live TV banners (`inputcommon`, 273 QML), keyboard (maliit, 85 QML), voice/search (203 QML), web apps |
| Key filter and launch redirect | configd `keyFilters`, ours first | Apps tile, notification drawer, entry points |

## Surfaces

The full catalogue of LG's UI on the set is `docs/SURFACES.md` (178 rows:
62 replace, 25 restyle, 24 off, 67 keep, of which 31 cannot appear on this
set). The table below is the summary; SURFACES.md is the source.

| Surface | LG today | LumaTV | Hook |
|---|---|---|---|
| Home | LumaHome over LG's Flutter Home (67 MB resident) | LumaHome only | Home stub (phase 1) |
| Apps tile | LG Store (`com.webos.app.discovery`) | Own all-apps grid | Launch redirect |
| Quick panel | 165-file QML, rebuilt per open | Rebuilt resident | System UI redirect |
| Input picker | 51-file QML, rebuilt per open | Rebuilt resident, own inputs only | System UI redirect |
| Volume and mute OSD | Compositor QML (`views/StarfishVolumeView.qml`); shows webOS's own counter | Rebuilt in the overlay layer, over Home, every app and every input; fed by the receiver, else the TV's own volume (below); LG's view patched out of the shadow module (`tools/volume_patch.py`) | Shadow module |
| Toasts, alerts, PIN, input popups | `SystemUI/Notification`, 38 files | LG's view kept for its contract and data layer, patched into the Luma look with no shadow layers (`lumatv notifications on`, `tools/notification_patch.py`); own visuals later | View swap |
| Launch splash, spinner, long-press ring | Compositor QML | Rebuilt | Shadow module |
| Live TV channel banner, INFO | `inputcommon` QML, drawn into Live TV's own picture | Rebuilt in the system layer from LG's tv/channel services (`system/channel_feed.rs`); LG's banner is blanked on Live TV's picture while it stands in (`compositor/mask.rs`) | System UI redirect + compositor mask |
| On-screen keyboard | maliit QML | Restyled | Overlay mount |
| Search and voice | `com.webos.app.voice` QML | Restyled or replaced | Overlay mount |
| Settings | Web app, +93 MB while open | Own Settings (below); LG's app themed only for its deep screens | Launch redirect + web theme |
| Settings sub-apps | Enact web apps | One shared theme | Overlay mount |
| Notification Centre | Web app | Own drawer | Launch redirect |
| Context menu, on-screen remote | Compositor QML | Rebuilt | System UI redirect |
| Recents | Drawn by LG's Home | Own switcher | Home stub |
| Multi-view frames | Compositor QML | Kept as LG's: Multi View is not used (Nitin, 2026-10-23) | None |
| Boot and power-off logo | Compositor QML | Own animation, three options each, option 1 default (Nitin, 2026-10-25); `docs/mocks/logo` | System UI redirect |
| Screensaver | Flutter | Own, keeping OLED pixel shift | Research |
| Nudges, sports alarm, store promotions | Compositor QML | Off (empty view) | System UI redirect |
| Ad and content-recognition overlays | Native | Off through LG settings | Settings |
| HDMI input banner, OK/INFO banners, no signal | `inputcommon` QML, drawn into the input's own picture | The input pill is rebuilt in the system layer (`system/banner.rs`); LG's launch pill is blanked on the input's picture while it stands in (`system/lg_mask.rs`, `compositor/mask.rs`, the claim Live TV's banner has). The OK and INFO banners and the no-signal screen are not blanked | System UI redirect + compositor mask |
| Power-off logo, startup cover | Compositor QML, `CoverUI` (bootd opens it; it launches the first app) | Power-off logo own (`MasterBrand` redirect); CoverUI's launch duty kept | System UI redirect |
| Standby screen (Always Ready, Gallery+) | `lifeOnScreenMode: alwaysReady`, LG art and clock | Off: the panel goes fully dark in standby (Nitin, 2026-10-23); instant wake kept | Settings |
| Voice listening bar, microphone indicator | `VoiceAgent` QML | Own voice bar for search only: app and title results from what is on the set, no LG cloud answers (Nitin, 2026-10-23); mic indicator always shown | Shadow module |
| Pairing prompts (SSAP "Connection Request", mobile PIN) | SystemUI alert, configd popup | Rebuilt; answered only with the remote | View swap |
| Pointer right-click menu | Compositor QML (Back/Home) | Rebuilt | Shadow module |
| App launch prompts (update required, unavailable) | SAM alerts | Rebuilt through the item contract | View swap |
| Quick Access (number keys) | Toast and slot alert | Rebuilt | View swap |
| Game Dashboard | HDMI game-mode overlay | Restyled; no PC is connected to this TV (Nitin, 2026-10-25, correcting 2026-10-23), so input details show what the HDMI source reports (4:4:4 chroma, refresh, VRR, ALLM) only when a game source is present; game mode, VRR and latency untouched | Overlay mount |
| Setting confirmations and recommendations | pqcontroller, ocp alerts | Rebuilt | View swap |

Messages that are never filtered or delayed, whatever LumaTV's state: US
emergency alerts (EAS), thermal shutdown, Magic Remote battery, LG Remote
Service sessions, permission and pairing prompts. They are restyled only
where the restyle cannot fail; otherwise LG's own is shown.

Keys LumaTV must not break: the hidden combinations (gear x3 AV reset,
Yellow 5 s, Green/Blue x7) and the one-key TV button path. Holding Home
(650 ms) is the LG-Home escape only; Screen Zoom moves to the context menu
(Nitin, 2026-10-23), so LG's 2.5 s Home hold is filtered.

The notification drawer opens from the bell on Home's top bar and by holding
the Settings (gear) key; the library opens from the Apps tile (Nitin,
2026-10-23). The gear hold must not collide with the gear x3 AV reset: a
hold is a single press held 650 ms, the reset is three taps.

The remote's app keys (Netflix, Prime Video, Disney+, LG Channels and the
rest) are set per key in Settings › Remote & pointer: open any installed
app, or do nothing (Nitin, 2026-10-23). The default is LG's target where that
app is installed and nothing where it is not, so no key starts LG's
auto-install.

Not owned: third-party app UIs (Netflix, YouTube, PlxNative), video, and the
Magic Remote pointer image (native; swap unverified). The pointer stays
supported: every surface has a hover state, and Settings › Remote & pointer
turns it off through `settingsservice` `general.remotePointer` for a
button-only remote. Turning it off removes accidental hover moves. Measured
on idle Home (2026-10-24, set booted 4 minutes earlier, so CPU figures are
rough): a moving pointer lifts presented frames from 37 to 51-53 fps and
compositor-side CPU from about 55 % to 66 % of one core, because LG's
compositor repaints the whole scene on every pointer move although the
pointer sits on the cursor plane. LumaTV's compositor moves the cursor
plane without a repaint. On this set the pointer appears only after the
scroll wheel is pressed, not on motion.

## Receiver: volume and controls

webOS's ARC volume is the TV's own up/down counter, not the receiver's level:
`audio/master/getVolume` reports `externalDeviceControl: true`,
`volumeSyncable: false`. It drifts whenever the Denon is adjusted from its own
remote or knob. The third-party Webos-EARC-Volume-Overlay reads that counter
and relaunches a web app per change, so it is neither accurate nor fast, and is
not used.

The LumaTV volume OSD takes its level from the Denon AVR on the LAN instead:
the receiver pushes every master-volume and mute change (`MV`, `MU` events),
so the OSD matches the front panel in the receiver's own units (dB or 0-98),
including changes made on the receiver. The connection lives in the native
helper (below) and is held open; the OSD only renders the last value. It can
also show input and sound mode (e.g. DTS Surround) on change. With the TV's own speakers, headphones or Bluetooth as the
output, or with the receiver off or not answering, it shows the TV's own volume and mute (`LS.audioService`) instead.

Before building:

1. Drift on the set (2026-10-24): three volume steps up and three down on
   the LG remote returned the Denon exactly to -44.5 dB, while the TV's own
   counter read 0 throughout. The Denon remote changes the receiver
   directly and sends nothing to the TV (no input event on any device), so
   the receiver's own level is the only true volume.
2. The receiver is a Denon AVR-S760H at 192.168.1.93 (D&M MAC prefix
   00:06:78). Its HTTP interface on port 8080 answers without a held
   connection (`/goform/formMainZone_MainZoneXmlStatusLite.xml`: power,
   input, absolute volume such as -34.5 dB, mute), so status reads never
   compete with Home Assistant. Push events need the telnet port (23), which
   Home Assistant's `denonavr` integration holds (`use_telnet: true`); the
   S760H accepts a second telnet client beside it (checked from the TV on
   2026-10-25: read queries answered, HA's steps pushed to both connections,
   HA's entity unaffected; `docs/research/native-helper-result.md`,
   "Receiver"), so the helper takes events over its own connection and
   commands can go over HTTP or that connection.
3. Volume keys still go to the receiver through HDMI-CEC as today. LG's own volume and mute popup never opens: `build_shadow`
   patches it out of the shadow module in the same restart that brings the display (`docs/research/volume-osd-result.md`).

The recorded AVR-S760H has no documented master-volume step-size setting. Its
[Audio > Volume manual](https://manuals.denon.com/avrs760h/NA/EN/GFNFSYwrfimgdw.php)
offers Scale, Limit, Power On Level and Mute Level; Scale changes absolute versus
relative display units, not half-unit increments. The native popup and read-only
Sound volume row preserve the actual half-unit level. Quick Settings already uses
the helper’s decimal `volumeText`; integer TV-only levels remain unchanged.

Settings › Sound › Receiver uses individual, model- and readback-qualified
controls over the existing helper connection. Missing evidence stays unknown;
conditional controls remain disabled when their current prerequisites are not
met. The identified AVR-S760H gets its manual's full set: the Movie, Music,
Game and Pure buttons and twelve sound modes, Quick Select, subwoofer, speaker
and LFE levels, the surround parameters, Audyssey, ECO and Zone 2 with mute.
Other identified models get power, input, Stereo and Direct; a model's missing
controls are left off the page. Zone 2 has its own source choices and reported
volume limit, independent of the main zone. Details:
`docs/plugins/denon-receiver.md`.

The helper accepts one typed setting write at a time and reports it applied only
after matching receiver readback on the same session. The native UI and helper
are built; deployment and acceptance of these controls on the TV and receiver
remain pending. The local fake-receiver smoke covers applied and failed readback,
disconnect without retry, and rejection of an old session.

## Native helper

Built (`helper/`, `docs/research/native-helper-result.md`): a static aarch64 musl
daemon of 2.4 MB (2,461,360 bytes with the AI and plugin modules), 5-6 MB resident
on the host (808 kB measured on the set at phase 1), at nice 10, idle while the
screen is off, with a loopback JSON API on `127.0.0.1:18731` (state, a long poll for
changes, settings, receiver nudge, refresh), a schema-checked settings store
(`base.weather`, `base.news`, `base.receiver`), weather and news saved first and
fetched later, the Denon's volume, mute and input, and the preload policy
re-applied at every switch-on. Proven on the set: the smoke test of the API, feeds
and receiver (35 of 35 checks) and the one of the AI-access (MCP) server (42 of 42;
its `--actions` and `--receiver` checks, which touch the TV and the receiver, were
not run). Built and host-tested, not yet run on the set: the plugin broker
(LumaShow's plugin API level 1, 12 end-to-end tests through LumaShow's own SDK).
`tools/lumatv` stages and starts it (`lumatv helper start|stop|status`; apply and
revert call the same code); Home's weather and news cards draw what the helper
serves through `kit/Helper.qml` and read its saved file at a cold start. What
follows is the design it was built to.

A static aarch64 helper in Rust runs beside the compositor, in the language
of LumaShow OS so the two share crates rather than reimplement them
(`plugin-api`, `lumashow-sdk`, `settings-schema`, `service-api`, `ha-link`,
`fetch`, `mdns`). A static `aarch64-unknown-linux-musl` build, linked with
`rust-lld`, runs on the set as is (hello world 588 KB). It holds the receiver
connection, the MCP server, the plugin broker and the settings data layer.
The compositor's userspace is 32-bit and stays that way; the helper does not
change rendering cost. News and weather parsing does not justify it on its
own: measured at 0-1 ms per feed on the compositor thread.

## Priority: the UI over plugins

The rule (Nitin, 2026-11-07): the UI and the compositor's render path always
come first and stay smooth whatever plugins do. On the set:

- The compositor's frame loop is SCHED_FIFO 20 and the Mali blob's submission
  threads FIFO 19 (`compositor/.../sched.rs`); its screen capture, recording
  and UI compiles run at nice 10.
- The UI client (`lumatv-ui`) runs at nice -10, ahead of LG's time-shared
  daemons and of the helper. It is not real-time: a real-time client ran ahead
  of the Mali blob's threads and the kernel's workers and cost refreshes.
  Its threads that serve the helper (the feed's poll and requests, their
  forwarder) and the display sync lower themselves to nice 10
  (`rustui/ui/src/host/priority.rs`); the key reader and the compositor's
  events stay at -10.
- The helper and every plugin run at nice 10. Bulk work no frame waits for
  runs SCHED_BATCH, which never preempts the thread it wakes beside: the
  guide's fetches, the weather map's tiles and prefetch, the tuner's listener
  and streams (`helper/app/src/sys.rs` `bulk_thread`), and plugin processes.
- The UI never waits on the helper. Requests and the poll run on their own
  threads, which parse the JSON; the helper's topics reach the UI loop as
  their latest values, one wake-up for a burst however long, drawn once
  (`rustui/ui/src/host/http.rs` `Pending`).

## Plugins

LumaTV hosts LumaShow's plugins, so one plugin package runs on every Luma
device. LumaShow's plugin API (`lumashow/docs/plugin-api.md`, level 1)
already fits: a plugin never draws. It declares settings pages, cards, quick
tiles, notifications and timeline items as records, and each device's shell
draws them in its own sizes and for its own input, so the TV draws a card
with remote focus at TV scale and the Show draws it for touch. Plugins are
static aarch64 binaries, and the Show, the Lenovo and the TV are all aarch64,
so the same build installs on each.

- The broker in the helper speaks the same protocol; records become QML
  surfaces in LumaTV: cards on Home, tiles in the quick panel, pages in
  Settings, notifications as LumaTV toasts.
- Everything a plugin contributes takes after the active theme (Nitin,
  2026-11-03): the shell draws plugin records only from the theme's tokens
  (palette, light/dark, glass type and depth, accent), with no colour, radius,
  material or font taken from the plugin, and a theme change applies live.
  Plugin data may carry meaning (a bulb's real colour, a chart's values), never
  styling. Plugins and apps with their own views read the same theme from the
  helper and follow its changes.
- Device facts in `welcome` (screen class, input methods: touch, remote,
  pointer, controller) are an additive field, for plugins with their own
  views that must adapt; record-only plugins need nothing per device.
- Home's own widgets (weather, news, at home) become first-party plugins once
  the host exists.
- The set's kernel has no user or network namespaces and no seccomp (only
  mount, pid and cgroup isolation), so the Show's sandbox cannot be
  reproduced: plugins run under their own user with mount, pid and memory
  limits, and only reviewed plugins are installed on the TV until network
  access per plugin is enforced another way.

Apps are the other kind of extension: full 64-bit programs with their own
window, drawn with LumaShow's toolkit on the 64-bit driver (Rendering stack),
listed and launched like any app. Plugins extend the shell; apps are places
of their own. An app runs as a card window registered with the app manager,
so Home, Back and the app switcher treat it like LG's; only the overlay
window type is proven so far.

## Rendering stack

LG's compositor (`surface-manager`) is Qt 5.12 eglfs on DRM/KMS (`card0`,
`lg1k`) with LG's Wayland server extensions (`libwayland-webos-server`,
`libWebOSCoreCompositor`) and `libvt` for video planes. Besides drawing, it
is the hub the rest of webOS talks to: SAM, WAM and other services call its
luna API (`com.webos.surfacemanager`: foreground app, recents, close by app,
input picker, quick settings, spinner, PIN overlay, multi-view, screen
visible, compositor capture and more), and every app, Netflix included,
reaches the screen through its Wayland extensions; protected video stays on
the hardware planes it places.

Hardware: four Cortex-A76 cores at 1.4 GHz, 2 GB RAM, a Mali-G52 with 3
cores, and a 64-bit kernel. Userspace is 32-bit throughout: LG ships only a
32-bit GPU driver (`libmali`, Bifrost DDK r46p0, 52 MB) for the 64-bit
`mali_kbase` module. The cost is CPU only, and smaller than it looks: with
2 GB of RAM the 4 GB address limit never binds, and the GPU, which carries
the blur and composition, runs the same shaders at the same speed for 32-bit
and 64-bit callers. Measured on the set with one Rust benchmark built both
ways (best of 3 runs): 64-bit is level at byte hashing (736 vs 686 ms), 8-10 %
faster at sorting and text parsing, and 31 % faster at float loops (91 vs
119 ms). The helper and plugins are 64-bit already.

- Compositor replacement: decided yes (Nitin, 2026-10-24) on the X1 and X2
  results below (`docs/research/shell-architecture.md`). LG's compositor
  repaints the whole 1080p window every frame on one thread, with LG's JS
  key filters and luna callbacks on the same thread; it holds 100 MB and
  13 % of a core at rest, and an idle LumaHome frame costs 2.8-3.4 ms CPU
  plus 8.1 ms GPU of the 16.7 ms budget. A Rust compositor would replace 56
  luna methods on 12 service names, the tvpower power handshake, 9 public
  webOS protocol files (84 requests, 49 events) and two small starfish
  protocols; WAM's contract is 8 window types. Video, copy protection and
  HDR never pass through a compositor: decoded frames sit in 137 MB of
  secure memory on the display engine's video windows, and the compositor
  only places them through videooutputd. Owning a spare plane beside LG's
  is not possible: the set has one CRTC, one connector and three planes
  (primary and overlay are LG's, the cursor plane carries LG's pointer), and
  only the DRM master can commit.
- Path: (1) the 64-bit Rust UI from LumaShow's toolkit as a client of LG's
  compositor, written so it runs unchanged inside LumaTV's own; (2) LumaTV's
  compositor built beside it (Phases, track C) and switched to only when it
  passes the gate on the set. The experiments behind the decision:
  - X1, failed (2026-10-24): a trivial 64-bit client over idle Home with
    wallpaper motion off held 51.2 fps for 60 s on contiguous buffers, 530
    of 3,085 presented frames took two vblanks (17 %), worst 33.4 ms; 47.9
    fps on `dma_buf_te` buffers. With a full-screen client in front LG's
    compositor spends 6.3 ms GPU and about 5 ms CPU per presented frame on
    composition alone, and the UI plane follows the content's refresh rate
    (50 Hz behind a browser page). LG's compositor cannot meet the 60 fps
    rule for any separate window, LumaTV's 64-bit UI included.
    What an own compositor gains, measured: direct scan-out of a full-screen
    app on the unused overlay plane (no composition cost), committing with
    an in-fence and rendering one frame ahead (CPU and GPU each get the full
    16.7 ms), damage tracking (a 4 px ripple now redraws 1080p for 7.5 ms),
    and a UI clock independent of the content's rate.
  - X2, passed (2026-10-24): every LG app draws through LG's 32-bit
    `libmali`, which binds only `mali_buffer_sharing` v5 (three messages)
    and hands over AFBC-compressed dma-bufs from `/dev/dma_buf_te`. A test
    compositor on a private socket imported them pixel-exact, 6 of 6
    frames, both with LG's driver (`eglBindWaylandDisplayWL`) and with the
    64-bit Rockchip blob, so an own compositor can be 64-bit and needs no
    buffer protocol code of its own.
  - X4, captured (launches, Quick Settings, Settings, browser, YouTube,
    input picker, toast, standby and wake, Netflix 4K Dolby Vision
    playback): the compositor's live contract is about ten pushed
    subscriptions (foreground app, focused window, window list, video
    window, input type, Home UI state) plus a few calls (`listRecents`,
    `systemUIManager/launch`, `launchDefaultApp {home}`, per-video
    `setDisplayWindowProperty`). Apps place their own video rectangle; the
    compositor reports it. During playback the compositor makes no luna
    calls; videooutput sends it four `setDisplayWindowProperty` calls and
    the rest is Wayland. PlxNative playback and PIN are still to capture.
  - Still open for an own compositor: LG's window and view behaviour (the
    webOS Wayland extensions), the tvpower handshake, punch-through and key
    routing.
  X1 failed and X2 passed, so LumaTV's compositor replaces surface-manager,
  with a watchdog and a firmware check that both fall back to LG's.
  - Status (2026-10-25, `docs/research/compositor-c2-result.md`). C2 passed on the
    set: the compositor on a private socket imports LG's AFBC buffers pixel-exact
    through LG's own libmali (6 of 6 frames) and through the 64-bit blob, serves
    `wl_shm`, and an unmodified LG Qt app mapped and drew 403 frames. C3 is built
    offline (16 px damage tiles in a 3-page ring, LumaShow's pacer vendored
    verbatim, an allocation-free planning path proven at 0 allocations over 200
    frames, frame skip, the KMS output with an in-fence and commits one frame
    ahead); its first window on the set got DRM master, the mode and the planes
    right, rendered a 1080p dma-buf quad in 0.4 ms (the shm upload costs 12-21 ms),
    and exposed a pacer clock bug (flip timestamps are `CLOCK_MONOTONIC`, the
    pacer's clock was process-relative) that is fixed and waits for its re-run.
    C4 is built offline: `lumatv-sm`, the 32-bit supervisor that registers LG's 12
    bus names and 56 methods and heartbeats the compositor, decides at start
    (enabled file, firmware fingerprint, recorded escape, fewer than two failures
    in a row) and otherwise execs LG's binary; evdev key routing with the hold-Home
    escape; the cutover script (`install`, `probe`, `trial`, `enable`, `disable`,
    `status`, `revert`). Facts from LG's units: `surface-manager-daemon.service` is
    `Type=notify` with a 1 s start limit of 10, `webapp-mgr.service` is `PartOf=` it and
    `ConditionPathExists=/tmp/lsm-ready`, so a compositor that is away leaves
    WebAppMgr `failed` and the web Home black until `reset-failed` and a start
    (`tools/tv-recover-home.sh`, run by every revert and fallback path). The bridge
    dry run found that ls-hubd refuses names for a binary with no role file, so
    registration under the real names is proven only by `cutover.sh probe`. Next TV
    steps, each its own slot: the bridge dry run, the KMS re-run, the probe and a
    120 s trial, then the gate, which makes LumaTV's compositor live when it
    passes.
- 64-bit drawing path: works on screen (2026-10-22). LG's `mali_kbase`
  speaks kernel interface 11.40 and accepts 64-bit callers. Rockchip's
  aarch64 Mali-G52 Bifrost builds (`libmali-bifrost-g52-g24p0`, g13p0 too),
  run with Debian bookworm arm64 glibc, libstdc++, libdrm, libwayland-client
  and libffi through their own loader from a private directory, report
  Mali-G52 / OpenGL ES 3.2.
  - Offscreen, against LG's 32-bit r46p0 driver with the same probe: a
    full-HD shader fill is equal (22.2 vs 21.9 ms, GPU-bound); 2000 small
    draws per frame cost 15.3-17.5 ms against 23.9-27.8 ms, about 36 % less
    CPU per draw.
  - On screen: the `-wayland-gbm` build is a client of LG's compositor
    (`wl_shell` plus `wl_webos_shell`, window type
    `_WEBOS_WINDOW_TYPE_OVERLAY`) and hands frames over through
    `zwp_linux_dmabuf_v1`. It allocates from `/dev/dma_heap/*`, which kernel
    5.4 lacks (`/dev/ion` exists with no heaps), so a preloaded shim answers
    those opens and `DMA_HEAP_IOCTL_ALLOC`. Full-screen window over Home,
    8 s per run, by buffer source:

    | Buffers | fps | Over 20 ms |
    |---|---|---|
    | 64-bit, DRM dumb on `card0` (contiguous CMA) | 60.2-60.8 | 2-10 |
    | 64-bit, Arm `/dev/dma_buf_te` (ordinary pages) | 55.9-56.6 | 35-41 |
    | LG's 32-bit driver, its own `mali_buffer_sharing` | 55.5-55.8 | 42-46 |

    The on-screen gain comes from contiguous buffers, not from 64-bit.
    Contiguous memory is scarce: 41-65 MB of CMA free (692 MB total, mostly
    held for video), and in standby a second 8.3 MB 1080p dumb buffer
    already failed. `dma_buf_te` (the exporter LG's compositor holds open)
    allocated twelve 1080p buffers from ordinary RAM without trouble.
  - Own swapchain without an interposer (2026-10-23): works and shows the
    right picture, but is slower. The windowless blob renders into three
    dma-bufs allocated once, imported with `EGL_EXT_image_dma_buf_import`
    and attached through `zwp_linux_dmabuf_v1` (the compositor offers only
    the linear modifier for ARGB8888), paced by `wl_surface.frame`:
    50.2-51.7 fps with 122-153 frames over 20 ms in 8 s. The cost is the
    import itself. The same 1080p frame (three clears and `glFinish`),
    offscreen, per render target:

    | Render target | 64-bit g24p0 | LG 32-bit r46p0 |
    |---|---|---|
    | Driver's own pbuffer or texture | 1.3-1.4 ms | 1.4-2.4 ms |
    | Imported DRM dumb buffer | 8.5 ms | 6.3 ms |
    | Imported `dma_buf_te` buffer | 29.0 ms | 30.4 ms |

    Imported memory costs both drivers 5-20 times the driver's own, so a
    renderer cannot draw into buffers it hands in. The driver's window path
    is fast because it allocates through what it takes for a dma-heap
    ("system-uncached") and treats the memory as its own.
  - Production shape: the driver's own window path (`-wayland-gbm`) with a
    minimal heap shim: it answers only opens of `/dev/dma_heap/*` and their
    `DMA_HEAP_IOCTL_ALLOC`, allocating DRM dumb buffers on `card0` and
    falling back to `dma_buf_te` when contiguous memory runs out; every
    other call passes straight through. The blob ships with LumaTV, so its
    version changes only with a LumaTV release that passes the gate. If the
    64-bit path fails to start, LumaTV draws through LG's 32-bit driver.
    The kernel-side alternative, a module adding `/dev/dma_heap`, needs LG's
    GPL source for 5.4.268 and is Nitin's decision.
    Built in `gfx64/` (`docs/research/gfx64-result.md`): the shim (opens of
    `/dev/dma_heap/system*` get a placeholder fd, `DMA_HEAP_IOCTL_ALLOC` tries a
    DRM dumb buffer on `card0`, then `dma_buf_te`, other heaps are `ENOENT`),
    `launch.sh` (preflight, then the client under the bundle's loader; a start that
    fails inside 5 s runs the 32-bit fallback with `LUMATV_GFX_PATH=32`), and a
    pinned fetch of the Rockchip blob and six Debian bookworm arm64 libraries
    (about 37 MB, fetched at build time, never committed). A helper or app on this
    path is started as `gfx64/launch.sh --fallback <32-bit build> -- <64-bit build>`;
    the 32-bit fallback runs at 55.5-55.8 fps and needs its own pacing. Smoke run on
    the set over idle Home with the screen on (2026-10-25): 8 s at 60.63 fps with 4
    frames over 20 ms and three dumb buffers allocated in 0.8-2.5 ms each; 20 s at
    59.81 fps with 6 over 20 ms (one dumb buffer and two `dma_buf_te` when CMA ran
    short, the fallback working as designed; that run carries LG's compositor floor).
    With the panel in standby the callbacks are unpaced (152.7 fps) and the smoke
    script refuses such a run. Production env names are `LUMATV_HEAP*`.
    Contiguous buffers hold during 4K Dolby Vision playback (Netflix
    Meridian, 3840x2160 at 59.94 Hz, 2026-10-24): three 1080p dumb buffers
    allocated and held 40 s with no decoder errors. CmaFree reads 4-9 MB
    while video plays and 31-34 MB after, yet every allocation succeeded,
    because the kernel migrates movable pages out of CMA on demand; that
    migration took 30-48 ms per buffer, so buffers are allocated once at
    start, never per frame or per open. Probe: `docs/research/m64/cmahold.c`.
  - Probe sources kept in `docs/research/m64/`.

- NPU: LG's own (`DNE`, vendor LGE, driver 1.0, `/dev/npu0`, module
  `npu_drv`), 0.4 TOPS, managed by `com.webos.service.aiinferencemanager`
  (`open`, `requestResource`, `installModel`, `getDeviceCapability`). Its only
  registered user is the picture controller's AI picture (`ai_pq`, 0.29 TOPS,
  priority secondary), which Filmmaker mode leaves idle; usage reads 0. The
  userspace is `libnpu` (`lgnpu_init/prepare/invoke`, offline-compiled
  `.lgnpu` packages through `libwebos_offline_nnhal`), with TensorFlow Lite
  and `libtflite-npu-delegate` on top. On CPU, TFLite runs LG's YOLOv3 int8
  detector in 421 ms and its sound model in 66 ms (4 threads); the delegate,
  loaded through `benchmark_model --external_delegate_path`, applies to none
  of LG's shipped models, so it needs options or a resource lease first.
  Spike: reverse the delegate's options and the inference manager's
  resource flow, then run one LG package with `run_lgnpu` and time it against
  the CPU. Uses for LumaTV come after that number: on-device scene
  classification for ambient light and picture profiles, or local voice
  commands (the microphone is Nitin's decision).

## Settings

LG's Settings (`com.palm.app.settings`, an Enact web app, 25 MB on disk,
+93 MB while open) is replaced by LumaTV's own Settings, drawn in the
compositor and resident like Quick Settings. It writes the same places LG's
app does (`settingsservice` categories such as `picture`, `sound`, `general`,
`option`, and the audio, network and input services), so LG's processing,
panel care and stored values are unchanged; only the screens are new.

- Layout follows LumaShow's Settings ("Live list"): a rail of sections, each
  with a glyph and a one-line summary of its current value, and a page with
  tabs, rows, sliders and switches. Same component kit as LumaShow, Lucent
  tokens, TV sizes.
- Sections: Picture, Sound, Inputs & devices, Network, Ambient light, Home &
  look, Remote & pointer, AI access, System. LG's roughly hundred items are
  curated into these; rare deep screens (expert calibration, channel tuning,
  legal, LG account, software update) stay LG's, themed, behind "More in LG
  settings" rows that open them directly.
- The Settings key, the gear on Home and Quick Settings' "All settings" all
  open it (launch redirect). Every LG Settings item, rare ones included, gets a
  native LumaTV page or row so LG's Settings app and menus never need to open
  and take memory (Nitin, 2026-10-25; inventory in
  `docs/research/settings-coverage.md`); one emergency "Open LG Settings" row
  stays in System.
- Minimal text on every screen (Nitin, 2026-10-25): a row shows its name and
  current value, a second line only for state the person needs; no
  explanatory sentences. What is not obvious sits behind one consistent help
  affordance on the row. Labels are short and use LG's names. The affordance is
  the info mark (`kit/LuInfo`) and its sheet (`kit/LuHelp`): a row's `help`
  opens on OK held or the Menu key; rules and the pattern for other surfaces in
  `docs/research/settings-ux-result.md`.
- Mockups: `docs/mocks/` (gallery `index.html`, mapping of LG's items to the
  sections in `settings-map.md`).

## Home layout

Home's cards sit on the grid of the layout simulator (`sim/` on the workstation, Nitin, September): twelve columns, a safe area, a
status bar, and rows that are a count or a list of pixel heights (the shipped file pins three: 222, 238, 392). `LayoutGrid.js` is the one
model of it, for LumaHome, Settings and the editor: a card is `{id, type, col, row, span, rows}`, no two overlap (a hidden card takes no
room), a change that would overlap is refused, and the three pixel rows become sixteen equal ones when a layout is first edited. The
owner's `layout.json` holds only what differs from the shipped file; Reset to default writes `{}`; no copy of a replaced file is kept.

- Settings › Home & look › Home widgets: each card Off, Small, Half or Wide (4, 6 or 8 of the 12 columns; one that does not fit says
  what is in the way and stays as it was), their order, Edit on Home, Reset to default.
- Edit on Home (that row, or OK held on a card): the cells where nothing is are drawn; the arrows choose a card, OK picks it up, the
  arrows move it a cell, OK sizes it, OK puts it down; Add (Clock, Weather, News, Smart home), Remove, Undo, Cancel, Save; Back asks before
  it throws a change away. The dock is moved and sized, never removed.
- Each card draws for the room it has, with no void and no clipped word (`docs/research/widgets-result.md`).
- From the workstation: the simulator's Save sends its layout to the TV over the SSH the workstation already has
  (`tools/layout_push.py`, started with `LUMATV_PUSH=1`), and `lumatv layout` is the same on the TV. The helper serves no layout page:
  its API is loopback only, and the one LAN listener the plan has is AI access (a listener for layouts would be a new network entrance,
  Nitin's to open).

Profiles (`docs/research/profiles-design.md`): Nitin and Isabel each have their own Home layout, dock and quick panel, look and text size, and
their own name and picture in the status bar; the LG account is not a profile. The helper owns them (`helper/app/src/profiles.rs`, `/v1/profiles`,
the `profiles` topic): `theme/theme.json`, `layout.json` and `tint.json` stay the working copy that Home reads, holding the household's keys plus
the active profile's, and a switch swaps the profile's part in them. Which key is whose is `payload/compositor/lumatv/profile-scope.json`. The
screens (picker, quick-panel strip, Settings > Profiles, PIN pad, first run) are the Rust shell's.

## AI access (MCP)

The native helper serves an MCP server so AI assistants (Cody, Home
Assistant's agents) can use the TV, with every permission held on the TV and
changed only with the remote. Principle 0 sets the shape: a confirmation an
AI can reach is not a control, so nothing an AI can do is able to grant,
widen or approve its own access.

- Assistants connect straight to the TV (Nitin, 2026-10-22). Off by default.
  Settings › AI access turns the listener on (LAN only, bound
  to the LAN address, private source addresses only). Turning it on opens a
  network entrance, so it is done by Nitin with the remote, never through
  MCP, a script or chat.
- Pairing: the TV shows a one-time code; the assistant presents it once and
  receives its own token, stored hashed on the TV. Tokens are created and
  removed only from the TV's screen. "Lock out all AI" revokes every token
  and stops the listener.
- Typed tools only: no raw luna, shell, key-injection or file tools, so an
  assistant cannot drive LG's screens or LumaTV's own menus. Each tool has
  a level set per assistant: Always, Ask on TV, or Never.

| Group | Default |
|---|---|
| See what is playing, power and input state | Always |
| Play, pause, volume, mute | Always |
| Open apps, switch inputs | Ask on TV |
| Change picture and sound settings | Ask on TV |
| Turn the TV off | Ask on TV |
| See the screen (capture) | Never |

- Never exposed, at any level: AI access itself, pairing, network and
  developer settings, uninstalling apps, resets, software updates, LumaTV
  install or updates, the microphone.
- "Ask on TV" opens a LumaTV prompt over whatever is playing: who asks,
  the action in LumaTV's own words, the assistant's reason labelled as
  its own, Allow once or Deny, expiring after 30 s. A denial pauses that
  assistant's requests until it is resumed in Settings. Every call is logged
  and shown in Settings › AI access.
- The prompt and the AI access page answer only to keys from a physical
  remote. All remotes reach the compositor as `lginput2` virtual devices (IR
  `LGE RCU` on event0, Magic Remote `LGE M-RCU` on event2-4, `IoT keypad`
  and others). Home Assistant's `webostv.button` presses (SSAP, port 3001)
  arrive on their own device, `Smart Remote RCU Input` (2026-10-24), so
  network keys are told apart from the physical remotes by device name and
  the prompt ignores that device. CEC keys from other remotes are still to
  measure; if they share a remote's device, approvals from that device go
  through HomeLabber's Face ID gate instead of the on-screen prompt.
- TV root bypasses all of this. While an AI holds root SSH on the set (the
  development path today), the permissions bind only assistants that use the
  MCP server; root access for development stays a separate decision of
  Nitin's.

Status: the server side is built in the helper and proven on the set (42 of 42
checks, `docs/research/native-helper-result.md`): off by default, no listener
before the physical OK, the pairing code shown only after it, an OK from the
network key device refused, 13 typed tools, a denial pausing the assistant. The
TV's side is built offline against a fake helper that models the `/v1/ai` routes:
the AI access page in Settings (switch, pairing, assistants, what each may do,
recent activity, lock-out) and the prompt (`AiPrompt.qml`, over Home only for now:
over an app it needs the notification view or a window of its own), which draws
`ai.prompt`, swallows the direction, OK and Back keys and answers nothing. Not run
on the set yet. Not built: the settings flow behind the physical remote that
switches a plugin on (`plugins/enabled.json`).

## Compositor startup

`QML_FORCE_DISK_CACHE=1` in `/var/systemd/system/env/surface-manager.env`
overrides LG's global `QML_DISABLE_DISK_CACHE=1`. It cut restart-to-Home from
about 5.8 s to 4.6-5.2 s and does not change cold opens. Adopt through the
tool, with the cache (6.2 MB, `/home/root/.cache/surface-manager/qmlcache`)
cleared on every stage change.

## Ambient light

LumaTV reads the colour of whatever the set is showing and drives the Hue
backlights and an RGBIC strip from it, with no Hue Bridge and no Hue Sync app.
It works during DRM playback (Netflix, Prime, Disney+), where frame capture
returns black on webOS 24 and 25.

Source: LG's own `libvtcapture.so.1` (32-bit, `/usr/lib`) has a histogram API
beside the frame capture: `vtCapture_initHistogram`,
`vtCapture_setPresetHistogram`, `vtCapture_getHistogram`,
`vtCapture_finalizeHistogram`. It returns colour statistics for 16 screen
zones straight from the video hardware. LG's Hue Sync service on the set
(`com.lighting.huesync.service/hue_sync_service`, read only as a reference)
`dlopen`s the library and calls exactly these, logging one r/g/b triple per
zone. hyperion-webos's `HISTOGRAM_OUTPUT` dump location is ordinary frame
capture, not this API.

Design:

- Capture runs in a small 32-bit process, because LG's library is 32-bit; it
  `dlopen`s the library as Hue Sync and hyperion-webos do, polls the zones and
  hands them to the helper. It holds the driver only while there is video and
  the screen is on, and releases it on standby.
- The helper maps zones to lights and smooths them. Features taken from
  HyperHDR as reference: time-based smoothing, brightness and saturation
  gain, per-light white balance and gamma, a dark threshold so black scenes
  turn lights low rather than flicker, black-bar handling for letterboxed
  films, and a delay setting to line light changes up with picture and sound.
- Hue backlights: the helper drives the bulbs straight through Zigbee2MQTT in
  Zigbee entertainment mode (`helper/app/src/ambient_z2m*.rs`), sending the
  same frames Bifrost's z2m backend sends, byte for byte, so neither a Hue
  Bridge nor Bifrost is needed (`docs/research/z2m-direct-result.md`). The
  HueStream path to a real bridge or Bifrost also exists (`hue.rs`); with
  both linked, Zigbee2MQTT is used. Plain MQTT light commands are too slow for
  sync and are not used. Gradient lightstrips take one colour per segment.
  The stream never runs while Zigbee2MQTT updates a device's firmware and
  slows down when the coordinator answers late (a 20 fps test aborted a leak
  sensor's OTA on 2026-10-25).
- RGBIC strip: WLED's UDP realtime protocol (DDP), per segment or per LED.
  ESPHome's WLED effect accepts the same protocol, so an ESPHome strip works.
  Vendor strips (Govee and similar) depend on their LAN protocol and are
  checked per model.
- Controls: an Ambient light tile in the quick panel (on/off, intensity), and
  a settings screen that places each light around a picture of the TV, with a
  test pattern. Off on Home and menus unless chosen.
- Gate: no measurable compositor cost; under 1% CPU for capture; light lag
  measured end to end and tuned with the delay setting; capture never stalls
  playback; tested on Netflix, Prime, Disney+, PlxNative, HDMI and Live TV.

Status (2026-10-26):

1. Probe: done on the set. 16 zones, about 8 changes a second, protected
   Netflix video included; the reader costs 1.15 % of a core at 10 polls a
   second (`docs/research/ambient-result.md`).
2. Picture side: the `vt_devmode` flag stays on (Nitin, 2026-10-26); the
   capture service and its role are on the set with the package. Not yet run
   as an everyday service with a light attached.
3. Hue side: built and tested against a fake broker. One test stream of these
   frames went to the Plant Room Fan Light on 2026-10-25 (whether it lit was not
   seen; Zigbee2MQTT reports no state during a stream). The OTA guard and the
   busy back-off are built and tested against a fake broker (4dd5a5b); their
   topic names are from Zigbee2MQTT's source, not yet seen live. Then Nitin
   links the broker on the set (`lumatv-helper z2m-link`, his MQTT password on
   standard input).
   Home Assistant has no Hue light in the living room (2026-10-26): its lights
   there are two Twinkly curtain lights, a Govee floor lamp and a Lutron Caseta
   dimmer, none of which LumaTV drives yet. Which lights follow the picture is
   Nitin's choice.
4. Strip: the DDP sender is built and tested against a fake socket; the strip
   is not set up. Ordered: BTF-Lighting FCOB WS2814 RGBW 4000K, 24 V, 5 m (14
   addressable sections per metre, 71 mm each), BTF 10 mm 3-pin FCOB connector
   kit for the corners, Gledopto Elite GL-C-619WL (ESP32, WLED, Ethernet,
   level shifter, relay) and a 24 V 100 W supply. About 58 sections around
   the 65-inch frame; bottom edge depends on wall mount or stand.

## Hardware census

One read-only slot on the set (2026-10-25, `docs/research/hardware-census.md`) ranked
what the SoC offers that LG's UI leaves idle, by benefit and feasibility over risk and
effort. None of the top five needs a kernel module. None has run: each needs its own TV
slot, and ranks 1 and 3 first need their call signatures recovered offline.

| # | Block | What it gives LumaTV | First experiment |
|---|---|---|---|
| 1 | Video tap and picture-engine histogram (`/dev/video60`, `libvtcapture`) | Per-zone colour statistics from the video hardware: the ambient-light input at under 1 % CPU | A 32-bit `dlopen` probe, 60 s each at Home, on HDMI and on Netflix |
| 2 | The TV's own audio mix (ALSA card 1: `MixerCapture`, `SoundEngineCapture`) | Audio-reactive lights and a loudness meter with no microphone | Five seconds from `hw:1,2` and `hw:1,3` while LG plays a tone, receiver muted; the DSP reset count checked |
| 3 | Hardware JPEG (`/dev/lg/mjpeg0`) | Poster and wallpaper decode off the CPU, a 4K still on a video window with no GPU, cheap screenshots for the gated view | A 1080p and a 4K JPEG through `DILE_JPEG_Decode`: ms and CPU against libjpeg-turbo |
| 4 | Hardware video decode (`video21`, `/dev/lg/vdec0-7`) | A looping 1080p wallpaper or screensaver on a video plane; LG's Screen Saver costs 54.5 % Mali and 60 flips a second, Home 10 % and 12.4 | 60 s of a looping 1080p HEVC clip through LG's pipeline in a test web app |
| 5 | Bluetooth LE through LG's `bluetooth2` service | Presence and BLE sensors for Home Assistant (raw HCI does not exist on this set) | Built as an ESPHome proxy in the helper (`docs/research/ble-result.md`); first on-set scan with Main's OK |

The NPU (0.4 TOPS, programs compiled offline into LG's own format, no public
compiler) is parked at rank 6; video encode, the 2D blitter, the TrustZone group and
the compressed-swap engine are left alone. Open for Nitin: any microphone path, key
custody for the AI-access secret, network-facing radio use and any kernel change.

## Reference: ecklf/lg-luma

Luma (MIT, Rust/SDL app) is a separate launcher app that the Home key is
rerouted to; LumaTV already owns Home inside the compositor, so only its
ideas are taken, not its architecture.

- Inputs on Home: `com.webos.service.eim/getAllInputStatus` gives each HDMI
  port's label and `connected` flag. Home gets an Inputs row (label, device
  icon, connected state), and each input has Auto / Always / Hidden, Auto
  meaning shown only while something is connected. The same data feeds the
  input picker.
- Device icons per input (console, PlayStation, Apple TV, streamer, computer),
  chosen from the CEC label or by the user.
- All-apps library for the Apps tile: categories (Streaming, Music, Gaming,
  Utilities, matched from app id and title), search with the system keyboard,
  favourites, hide and restore. Luma's filter for what counts as a user app
  (drop invisible apps and system `com.webos.`/`com.palm.`/`com.lge.` ids
  unless marked visible; keep Live TV) is a sound starting rule.
- Key hints along the bottom edge ("OK Open", "Hold OK for options").
- Icons: Lucide (ISC licence) as the UI icon source, rendered once to the
  sizes in use, replacing the hand-drawn PNG set.

## Reference: rudra-avatar/Hearth

Hearth (MIT) is a web launcher that a watcher brings forward over LG's Home.
Taken:

- Boot logo: LG's hidden "Show LG logo when turning on" is
  `settingsservice` `other.lgLogoDisplay` ("on" on this set). Part of the
  clean cold start with the Home stub; offered as a setting, put back on
  `lumaglass off`.
- Saved first, fetched later: the last weather reading and news items are
  written to `/var/lib/lumaglass/cache` and drawn at once on a cold start,
  then refreshed; a reading older than 6 hours is not shown, and failed
  fetches retry after 2, 10 and 30 minutes.
- App library: hold OK for Move to start/left/right/end, Hide and
  Uninstall. Uninstall is offered only with positive evidence the app is
  user-installed (under `/media/developer/apps` or `/media/cryptofs/apps`,
  not a `com.webos.`/`com.palm.`/`com.lge.` id, never LumaTV, Home or the
  Homebrew Channel).
- Back on the dock row jumps to its first tile.
- Wallpaper slideshow from a USB drive or `/media/developer`, with interval
  and shuffle; pictures over 8 MB or 25 megapixels are skipped with a reason.

## Reference: other webOS projects

Survey of the GitHub and r/webos homebrew projects from 2025-26. Phase in
brackets.

Rendering and measurement (plx-native, liquid-glass launcher):

- Blur cost follows the merged blurred area, not the number of panels: on
  plx-native's webOS 4.5 set 60 fps held under about 300k blurred pixels and
  fell to 24 fps full screen, and two panels far apart cost more than two side
  by side. Glass stays grouped; the budget is re-measured on the C4 [1].
- Each presented frame carries a fixed compositor charge (23-26 % of
  compositor time there, more than the whole app). Anything with a clock or
  animation, including the screensaver and ambient overlays, presents only
  when something changes [1].
- The GPU profiler read 45 fps on a 60 fps run; frame-rate claims come from
  unprofiled runs that count presented frames [1].
- Focus: the highlight moves at once; lift and scale animate only after focus
  rests 150 ms, and further moves cancel the pending animation. Animating
  glass per key press took that launcher from 16.8 ms to 127 ms mean frame
  time [1].

Input (rawin-launcher, HomeBack):

- OK acts on release, not press: acting on press lets the release reach the
  app underneath, which can launch a second app. Hold OK (700 ms) is the
  secondary action [1].
- The key filter fails open: a key is swallowed only while LumaHome is
  answering, so a hung LumaHome never traps the remote. Holding Home (650 ms)
  opens LG's Home as a manual escape, beside the heartbeat fallback [1].
- Magic Remote pointer off is `settingsservice` `general.remotePointer` ("on"
  on this set); no input injection needed.

Home and inputs:

- Live HDMI preview on the Inputs row (webos-nxe): a muted
  `service/webos-external` video only after focus rests on a connected port,
  torn down on the next move, so no video pipeline is built while scrolling.
  `getAllInputStatus` reports presence as `activate` on webOS 10 [3].
- Favourites: defaults written once, so an update never reorders the saved
  list (rawin). Per-app rename, recolour and custom icon (webos-23-custom-home)
  [3].
- Dynamic tint from the wallpaper: sample at 32x18, bin each channel into 8
  levels, skip near-black, take the most common bin; a newer wallpaper cancels
  a running sample (liquid-glass launcher) [1].
- Hero row of trending titles filtered to installed apps, OK opening the app
  (lglow; needs a TMDB key) [7, optional].
- Trial deploys (webos-home): file hashes checked before each bind mount, and
  a new Home build rolls back after 120 s unless confirmed. Used when the Home
  stub is productionised [1].

Screensaver [8]:

- LG's screensaver is not a foreground app; `tvpower/power/getPowerState`
  reports `"Screen Saver"` and `turnOnScreen` ends it (lumen-webos).
- `com.webos.app.screensaver` on this set is a Flutter bundle, so the QML
  bind-mount of webosbrew/custom-screensaver does not apply; the replacement
  is drawn in the compositor on that state.
- Under LG's compositor LG's saver window is above the fullscreen container,
  so a saver drawn on the `Screen Saver` state is not seen (round 8). The
  saver answers LG's own idle question instead: tvpower asks its screen saver
  list whether the saver may start, LumaTV is on that list whatever is in
  front and always says no, and the saver draws in the `Active` state with
  LG's app never started, over Home or any app without a video
  (`docs/research/saver-own-result.md`; no SAM restart, nothing persistent;
  LG's saver is back whenever LumaTV is not running: tvpower drops a client
  whose connection ends).
- Burn-in rules (tv-tools, zzeppieri): mostly black, moving elements, scenes
  45-75 s with 4 s black fades, dim to 60 % over an hour, a clock that drifts
  to a new spot every 60 s; standby after a set number of hours.
- Art mode: public-domain paintings with mattes and frames (Lumen Gallery),
  stored on the set with per-image licence checks rather than fetched at
  view time. Next picture decoded before the swap, 1.4 s opacity crossfade,
  broken pictures skipped after 300 ms, weighted shuffle across
  collections, a quick bar (Previous, Like, Hide, Next). Frames and mattes
  orbit and dim with the picture; Lumen Gallery's static layers have no
  burn-in protection.

From Lumen (`docs/research/lumen.md`) for Home [1]: the focused tile grows
without a clip (a clipped scale rebuilds a mask every frame); wallpaper
image and motion are released 5 s after Home is hidden; only the first row
is built at start, the rest 3.5 s later or at the first key, and wallpaper
motion starts after 1.5 s without a key; a hover counts only when the
pointer moved (a resting pointer otherwise fires hover on whatever slides
under it); wallpaper dim Off / At night / Always; focus strength Subtle /
Normal / Strong.

Receiver OSD [4]: receiver values older than 6 s without a successful read are
hidden rather than shown stale (webos-av-overlay).

Platform findings:

- `libvtcapture` has one owner: a second `vtCapture_init` fails with code 11
  (scaler busy), so the ambient histogram and any frame capture cannot run
  together (lg-hue-sync). That project's bridge client accepts only Hue's own
  certificates, so it would not talk to Bifrost.
- Apps can be restored from a CRIU snapshot that ignores changed files, with
  the pid they were dumped with. A launch restores from CRIU's working copy in
  `/tmp/checkpoint/<app>`; `/mnt/lg/cmn_data/checkpoint` is only LG's
  persisted second copy (on this set it holds only `inputcommon`), and
  `invalid_img` there does not force a cold start. `lumatv inputcommon on`
  sets the working copy aside (`docs/research/lg-restyles-result.md`).
- HbbTV is already off (`option.hbbTV`).
- LG hard-codes public DNS servers and DNS-over-TLS, so a hosts-file blocker
  is incomplete without redirecting DNS; that redirect is a network change and
  Nitin's step. If blocking stops LG's time sync, the clock is set from the
  HTTP `Date` of two agreeing sites.

Not taken: locking the SSAP port 3001 to localhost (Home Assistant controls
the set through it), neutralising the remote microphone (voice uses it),
lginputhook's admin server (LAN port with path traversal), self-updaters, and
webos-mcp (raw control with no on-TV permissions; LumaTV's own MCP server
above replaces it).

## Phases

1. Foundation: component kit, tokens, Manrope everywhere including the web
   theme, startup warm-up, frame-probe harness, a registry of every surface's
   state and fallback, the native helper, the disk cache, and LumaHome in
   LG's Home's place (Home stub, see Glasshouse). Done: kit, tokens, Manrope
   (QML, web theme, Quick Settings), the fail-open key filter, the focus rule,
   the wallpaper tint, the disk cache, the Home stub, the warm-up, the harness's
   per-surface gate, the helper's start and stop and Home's cards fed by it, and
   the registry of every switch and its way back (`lumatv surfaces`: one entry per
   switch, `on` read from the flag or state the switch's own verb uses, and the
   call that returns LG's version).
2. Notifications: toasts, alerts, PIN prompt, input popups. Built offline: LG's
   view staged and patched on the set (Manrope, the palette, the accent for LG's
   red, the alert centred, DropShadow layers off) with LumaTV's own toast at the
   top right, pointed at through `changeSystemUIView`; the toast and alert are
   gated against LG's own (`gate.py --surfaces toast,alert`) on the set. Open:
   the input popup in the mock's look (`docs/mocks/18-device-connected`), a title
   and an app icon on the alert. The PIN prompt keeps LG's own screen in the
   patched look and gets no separate check (Nitin uses no PIN, 2026-10-25).
3. Quick panel, Settings, and AI access (MCP server, permissions, prompt).
   Settings is a layer of Home from the gear with two pages so far (Home & look,
   AI access) and a last row that opens LG's Settings; Picture, Sound, Inputs,
   Network, Ambient light, Remote & pointer and System (mocks 01-03, 24, 30) are
   next, each a page of the same shell. Hosting it as its own window, so that it
   opens over apps and under LumaTV's compositor, is open (a system-UI entry
   through configd, as Quick Settings is).
4. Input picker, the receiver-fed volume and mute OSD, and ambient light.
5. Launch splash, spinners, context menu, on-screen remote. The boot and
   power-off logos are built (windows for LG's `BootLogo` and `MasterBrand`, three
   options each in `payload/compositor/lumatv/logo`, `lumatv logo on|off`); the
   power-off one is verified on the set (option 1 on), BootLogo needs a cold boot
   to see; the choice among the options is the owner's (`logo.on`, `logo.off` in
   `theme.json`; option 1 is the default).
6. Restyles in other processes: Live TV banners, keyboard, search and voice,
   the shared web-app theme. Built offline, not yet seen on the TV (TV check in
   `docs/research/lg-restyles-result.md`): the input and channel banners, INFO
   cards, no-signal screen, banner position editor and prompts (`lumatv
   inputcommon on|off`), and the keyboard window's motion (`lumatv keyboard
   on|off`). Still to do, for want of source: maliit's keys and LG's Search app.
7. Removal: nudges, ads and store promotions off; LG's telemetry, ad and
   app-push services removed outright, not only stopped, with two reversible
   profiles, `ads` and `lean`, that trim webOS to what it needs (Nitin,
   2026-10-25; the work of `docs/research/declutter-result.md`, `tools/declutter.sh`).
   `lean` is applied and persisted on the set (Status); Prime Video stays unless an
   LG surface clearly pushes it. Still to do: the Apps tile to the own grid and the
   Notification Centre to the own drawer.
8. Background preloads: `lumatv preload on` (YouTube, LG Channels, the browser and
   Prime Video dropped from the list, Netflix kept) is built; the A/B on the set
   (slot 2) showed no warm-start gain, because the list only matters at a cold start
   and closes nothing that runs; it is applied for the memory it frees. The
   screensaver is to be replaced. Research first, under the app-manager
   constraint below.
9. Plugins: the broker on LumaShow's plugin API, TV drawing of cards, tiles,
   settings pages and notifications, and Home's widgets moved to plugins.

Track C, the compositor, runs beside phases 1-9 and switches over only
when it passes on the set:

- C1: finish the X4 capture (standby and wake, Netflix, PlxNative, the
  input picker) so the whole contract LG's apps and services rely on
  is known before code is written.
- C2: a 64-bit Rust compositor on a private socket, built on the X2 import
  path, running LG's apps unchanged: the webOS Wayland extensions, the 56
  luna methods, the tvpower handshake, key routing, punch-through and video
  placement through videooutputd.
- C3: the 60 fps work LG's compositor cannot do: a full-screen app scanned
  out directly on the overlay plane, commits with an in-fence and one frame
  rendered ahead, damage tracking, and a UI clock independent of the
  content's refresh rate.
- Status 2026-10-25: C1 done; C2 passed on the set; C3 and C4 built offline and
  first-run partly on the set (see Rendering stack). `lumatv` owes the enable
  path: the early boot hook binds `lumatv-sm` over `/usr/bin/surface-manager`
  when `compositor/enabled` exists, the recorded LG binary's size and mtime still
  match and the path is not already mounted; `lumatv compositor on|off|status`
  wraps the cutover script; a live LumaTV compositor is recognised by its process
  and the mount, never by `QML2_IMPORT_PATH`, the Home stub's guard never gives
  LG's Home back for it, and the tool never restarts `surface-manager-daemon`
  while `/tmp/lumatv-recover.lock` exists.
- C4: cutover with LG's compositor kept installed: a watchdog and a
  boot-time firmware check switch back to it on any failure, and the hold-
  Home escape forces it. Gate: the X1 test with zero frames over 20 ms in
  60 s, every surface gate met, and Netflix, HDR, Dolby Vision, input
  switching, standby and wake all passing scripted tests. Passing the gate
  makes LumaTV's compositor the live one at once; Nitin's go is not awaited
  (Decided).
- Every LG firmware update: LumaTV starts on LG's compositor until the
  contract checks pass again on the new firmware.

## Glasshouse

Glasshouse (rorygallagher2024/lg-webos-dashboard) is installed on the set: a
Node server (`/var/lib/tvweb`, about 34 MB resident) that bridges the TV to
Home Assistant over MQTT and holds LG's ad and telemetry hosts blocked with a
bind-mounted `/etc/hosts`. LumaTV coexists with it and does not duplicate
what it already does.

- Background services. Glasshouse masks LG daemons under
  `/run/systemd/transient` and holds them down from a boot hook. Running now
  and switchable there: `uploadd`, `rdxd`, `contentminer`, `nudge`,
  `remotelogger`. Nitin's decision of 2026-10-25 goes further: telemetry, ad,
  promotion and app-push services are removed entirely, not only stopped, and
  webOS is trimmed to its essentials through two reversible profiles, `ads`
  and `lean`. That is the declutter work (`tools/declutter.sh`,
  `payload/declutter`), which owns the list of services; `nudge.service` off
  stops nudges at the source.
- App manager restarts. Swapping the screensaver's runtime (Flutter to QML on
  webOS 10) or hiding system apps through `appinfo.json` bind-mounts needs SAM
  restarted, and on webOS 10 and 11 that restart has been followed by lost
  picture, lost ARC sound and dead HDMI-CEC until a power cut (Glasshouse
  #366). This set sends sound to the Denon over eARC, so LumaTV never
  restarts SAM: a replacement screensaver either lands before SAM first starts
  (the early boot hook, if it runs first) or is drawn by the compositor.
  System apps are hidden in LumaTV's own launcher, not through
  `appinfo.json`.
- OLED care. The luna calls Glasshouse uses are a ready source for an OLED
  care screen in the curated settings: `panelcontroller/getPanelUsageTime`,
  `tv.display/getClearPanelNoiseStatus` and `requestClearPanelNoise` (Pixel
  Refresher), `oledepl/getGlobalStressReduction` and `getTemporalPeakControl`,
  `tv.systemproperty` `OledGSR`/`OledTPC`.
- Game Optimizer. Its per-input settings (genre, prevent input delay, VRR,
  FreeSync, ALLM, black stabiliser) and the live VRR refresh readout are
  candidates for a quick-panel game card.
- Screensaver designs. Its QML screensavers (clock, starfield, bokeh) keep
  every element drifting to avoid retention; LumaTV's screensaver follows
  the same rule.
- Version on the set predates Glasshouse Home and Remote keys (no
  `home.json`, no `glasshouse.remoteKeys`). Both hook what LumaTV owns: the
  Home key and the first slot of the compositor's key-filter chain. Neither is
  switched on while LumaTV runs; an update of Glasshouse is checked for
  that.
- Key-filter writes: writing `com.webos.surfacemanager.keyFilters` reloads
  every filter and reruns LG's `init()`, which in Game mode opens the Game
  Dashboard. Glasshouse keeps one fixed filter file in the chain and passes
  its settings through a configd value the filter subscribes to. LumaTV's
  filter does the same and is written to the chain only when absent.
- Apps kept ready (phase 8): preloads are configd
  `com.webos.service.preloadmanager.supportAppList`; on webOS 10 the preload
  manager forgets the stored value at every switch-on, so `setPreloadPolicy`
  is sent again at each wake. Glasshouse already does this; LumaTV uses it.
  On the set: Netflix, YouTube, Prime Video, the browser and LG Channels are
  enabled. `lumatv preload on` (`tools/preload.py`, list in `payload/preload.json`)
  saves LG's list once in `preload.orig`, writes it back with YouTube, LG Channels,
  the browser and Prime Video off, tells the running preload manager, and records
  the ids in `preload.json` for the helper, which sends `setPreloadPolicy` again at
  every switch-on; `preload off` and `revert` restore each entry as LG had it.
  Netflix stays warm.
- Retiring LG's Home: built on 2026-10-25 and left on (`lumatv homestub
  on|off|confirm|status`; tests and the way back in
  `docs/research/homestub-result.md`). The mechanism proven by hand on
  2026-10-22 held: a web stub with `appCategory: ["home"]` and `visible:
  false` bound over `/usr/palm/applications/com.webos.app.home`, SAM made to
  read it by `blockSystemApp` then `releaseBlockSystemApp` (type `web` in
  under 0.1 s, block list byte-identical, no SAM restart), LG's Flutter
  process stopped. Measured: Home's process 72-80 MB RSS (PSS 36-46 MB) to
  one WebAppMgr renderer at 32 MB (PSS 15 MB); Home key to Home 0.32 s against
  0.33 s; idle compositor CPU unchanged; the guard 0.05 % of a core. Passed:
  Home key from YouTube and the browser, closing the last app, standby and
  wake, six reboots (stub mounted at uptime 15 s and Flutter Home never ran;
  Home on screen at 39.7-40.5 s as before, but 65 s on the first boot after an
  install, when WebAppMgr, which restarts with the compositor, was slow, and
  once a black panel when the launch went into a WebAppMgr that was closing:
  the launch now waits for the new one, and two reboots after that had Home
  up at 40.4 s and 40.2 s), the
  120 s trial rollback, OK on the toast, the hold-Home escape in 2.1 s, the
  heartbeat fallback in about 6 s, a compositor restarted without the module
  and a LumaHome that fails to load (LG's Home in 4 s and 1.5 s), revert, the
  AVR still listed on HDMI 2 and volume reaching it. Not moved: the Home-return
  page-in gaps (Phase 1, item 3). Open: a power-on that opens Home starts
  Flutter Home about 1 s before the early hook mounts the stub, since bootd
  launches it at 13.9 s and the hook runs at 15 s; `homeAutoLaunch` is left as
  the owner set it.
- Recent apps: `com.webos.service.recent/listRecents` with snapshots, closing
  with `closeByAppId` (native) or WebAppMgr `killApp` (web) before
  `removeRecent`, since removing the card alone leaves the app running on
  webOS 10. Back on Home opens it.
- Picture details for the input picker and quick panel: the HDMI signal
  (resolution, refresh, HDR10/HLG/Dolby Vision, VRR, ALLM) and the picture
  mode LG keeps for that input and dynamic range.
- Last opened ordering for rows, and a "what was last on" card on Home.

## Safety

- Each surface has its own switch and falls back to LG's; `lumaglass off`
  reverts everything.
- Boot verifies every redirect and restores LG's entry for any that will not
  load; the firmware fingerprint check catches LG rewriting the underlying
  files.
- Modal alerts, input switching and power controls get scripted
  tests before cutover. Picture Mode stays FILMMAKER MODE throughout.

## Decided

- Installing LumaTV builds on the TV counts as installing an app under Principle 0: each
  install goes through Nitin's Face ID gate (HomeLabber `run_command` on beastnas running the
  installer in the Cody container, approved on his phone), or Nitin runs it himself. A yes in
  chat does not count (Nitin, 2026-10-26 17:21; gate in place 18:02).
- LG's compositor stays live for now (Nitin, 2026-10-26 14:12, after gate 9). LumaTV's
  passes every safety check but draws a black Home and none of the QML surfaces yet;
  its frame timing, those surfaces and the quick panel's lag over Netflix are parked
  for later.
- Volume display: a slim bar at the bottom centre (Nitin, 2026-10-25 22:20, mockup
  `docs/research/volume-osd/renders/volume-sheet.png`). It shows only while the volume
  changes; the mute mark sits in the top corners over apps, clear of subtitles.
- Focus cue: no line under the focused item (Nitin, 2026-10-23, replacing
  the earlier "keep the bright lower edge"). The focused item lifts, its
  glass brightens and a soft accent halo spreads under it; tabs and
  segments, which do not lift, rely on the brighter glass and the halo.
- Dark-mode depth: a step stronger than today's Home, so panes lift further
  off the wallpaper (Nitin, 2026-10-23).
- Home wallpaper motion: about 10 updates a second, so idle Home stops
  redrawing at an uneven 36 fps (Nitin, 2026-10-23). Measured cause
  (`docs/research/perf-tweaks.md`): the wallpaper's 33 ms timer and the
  clock's 160 ms second-hand animation run on separate clocks, adding about
  9.6 frames a second and a 50 ms hitch every 1.5 s. Both move to one
  shared 100 ms clock, with the wallpaper phase taken from elapsed time.
- QML disk cache on, cleared on every stage change (Nitin, 2026-10-23).
- The set is wall-mounted: the strip runs all four edges, the 5 m strip on
  order (Nitin, 2026-10-23).
- Live TV is rarely used: phase 6 restyles the channel banner; no guide
  (Nitin, 2026-10-23), until he asked for one (2026-11-03): the Rust shell's
  channel guide answers LG's guide screen, and LG's stays the fallback.
- Background preloads: only Netflix stays warm; YouTube (135 MB), LG
  Channels (100 MB) and the web browser (72 MB) are dropped from
  `preloadmanager.supportAppList`, about 307 MB, re-sent at every wake as
  webOS 10 requires (Nitin, 2026-10-23); Prime Video (70 MB) too, and Live TV
  need not be kept ready: it is used rarely (Nitin, 2026-10-25). The HDMI input
  apps stay ready so switching inputs is instant (Nitin, 2026-10-25). Phase 8.
- Light sync capture: the `vt_devmode` flag file, LG's developer switch that
  also relaxes the capture service's caller check, stays on for everyday light
  sync (Nitin, 2026-10-26 20:21 PDT; created on the set 23:22 EDT). `lumatv
  revert` removes it with the capture service.
- Light-sync capture service: LumaTV's colour reader is installed with the ipk
  as a registered native service whose LS2 role allows reading screen colours
  (LG's histogram capture) and nothing else; it is removed with LumaTV. Its
  readings are never exposed to AI access (Nitin, 2026-10-25).
- Light-sync reader rate: 10 polls a second, about 1.9 % of a core measured,
  above the 1 % budget, accepted so the lights follow every change the set
  reports; the reduce is to be optimised toward 1.2 % (Nitin, 2026-10-25).
- Voice search: speech becomes text through Nitin's Home Assistant Assist
  pipeline, never LG's cloud; the result fills LumaTV's search (Nitin,
  2026-10-25). It listens with the TV's built-in microphone (ALSA hw:1,0), so
  LG's voice services stay stopped, and uses the local "Local (Kokoro +
  Whisper)" pipeline so speech stays in the house (Nitin, 2026-10-25).
- The 64-bit card app (`org.nphil.lumatv.card`) may be installed on the set
  for its TV checks, and the capture-service probe slot may run (Nitin,
  2026-10-25). Also approved for 2026-10-25: one full restart of the set to check
  the power-up logo and a test of a second Denon control connection beside Home
  Assistant's.
- No PIN checks: Nitin uses no PIN (no app, channel or purchase locks), so the
  PIN prompt is left out of TV checks and the cutover gate (Nitin, 2026-10-25).
- Music Assistant plugin, later (Nitin, 2026-10-25): the TV as a Sendspin
  player in Music Assistant, with now-playing, browse, queue and transport on
  the TV, ported from LumaShow's Music Assistant client. Not started before
  the current surfaces are finished and on the set.
- Overnight 2026-10-25/26 (Nitin, 23:01): LumaTV's compositor stays live if
  the full gate passes (automatic fallback armed); TV screen tests may run
  overnight, light-sync tests only dim and brief on the Plant Room Fan Light
  (a Hue bulb on Zigbee2MQTT; no WLED strip exists yet and the living-room Hue
  bulbs are not paired), put back as found;
  LG's Settings app is switched off once LumaTV's pages pass on the set (the
  emergency "Open LG Settings" row stays); the GeForce NOW app is started on
  the workstation in parallel with finishing LumaTV.
- Frame-rate matching (Nitin, 2026-10-25): every video plays at its own rate
  with no judder. Measure first: LG's display engine already picks its output
  rate for decoded video (50, 60 or 48, and 120 Hz HFR; `_vsc_check_fr`,
  `docs/research/gfn-444-vrr-result.md`), so apps on LG's decoder may match
  already [INFERENCE]. The check plays 23.976 to 59.94 fps clips in Plex,
  YouTube, Netflix and HDMI 2 on both compositors and reads the panel rate;
  LumaTV's compositor must keep whatever LG's does. HDMI sources match only
  if the source sends the native rate (Apple TV: Match Frame Rate).
  Requirement: no flash, black frame or stutter when the rate changes. Design
  direction, to confirm by measurement: keep the panel at 120 Hz, which shows
  24, 30, 60 and 120 fps with an even cadence and needs no switch; only the 25
  and 50 fps family needs 100 Hz, and that switch happens once, before the
  video's first frame (during the app's launch or loading screen), never in
  the middle of playback. The check records how long any switch blanks the
  panel. HDMI sources that change their output rate always resync the link
  (a short black picture on any TV); that part is the source's.
  Nitin (2026-10-25): the TV's own apps are the main way to watch; the Apple
  TV is to be retired or kept only as an Apple Home hub (HA shows it off for
  the past 10 days). Frame-rate matching therefore targets the TV's own
  decoder paths; HDMI 2 is secondary.
  Read from LG's kernel source (`docs/research/framerate-result.md`,
  2026-10-26): on this set the output is 120 Hz for the 24, 30, 60 and 120
  fps families (5:5, 4:4, 2:2, 1:1, phase-locked to the decoder's clock) and
  100 Hz for the 25/50/100 family, switched at a video's first frame, before
  its window is shown (round 11, 2026-10-26); the 48 Hz case is compiled out.
  Nothing to build for LG's apps. After a 25/50 video the output stays at
  100 Hz until the next video; a camera stream never takes it there, because the
  helper declares its rate as 30 or 60 (`vwin-refresh-result.md`). No player
  pre-switches: a connect applies the previous stream's rate anyway.
- Name: LumaTV (Nitin, 2026-10-23), kept easy to change again. The shown
  name and every internal identifier come from one file (`brand.json`:
  display name, short id, app id, data directory), read by the build, the
  tool, QML and the web theme; nothing hard-codes the name. Phase 1 starts
  with the switch from `lumaglass`: app id `org.nphil.lumatv`, data in
  `/var/lib/lumatv`, repo renamed on the forge, and the tool migrating the
  old data directory and removing the old app on first run.
- LumaTV replaces LG's compositor (Nitin, 2026-10-24): it is the only way
  to meet the 60 fps rule (X1: 51.2 fps, 17 % of frames late for a trivial
  client). Built in stages (track C) beside the surfaces, switched to only
  after passing on the set, with automatic fallback to LG's compositor and
  a re-check after every firmware update.
- LumaTV's compositor becomes the live compositor as soon as it passes the
  C4 gate on the set, without waiting for Nitin; LG's compositor stays
  installed as the automatic fallback (Nitin, 2026-10-25).
- Settings layout and sections: the approved mockups (`docs/mocks`, batches
  1-3) are the curated list (Nitin, 2026-10-25).
- LG's telemetry, ads, promotion and app-push services are removed entirely and
  webOS is trimmed to essentials, as two reversible profiles, `ads` and `lean`
  (Nitin, 2026-10-25). Prime Video stays unless an LG surface clearly pushes it.
- LG's power-on and power-off logos are replaced by LumaTV's, three options of
  each rendered to `docs/mocks/logo`, option 1 the default (Nitin, 2026-10-25).
- The X1 probe (a third-party client's own swaps) passes when the compositor logs no
  late flip of its own and the probe's gaps over 20 ms are no more than under LG's
  compositor in the same run length. LG's compositor shows 4-7 such gaps per run
  (swapchain fill and late client commits, 2026-10-27), so zero is not a fair bar for the
  client's side. `X1_PRIME` stays 4.
- Decisions of 2026-10-28 (Nitin): the quick panel docks at the right edge (mock 10); the
  volume bar rises clear of subtitles only while an app is in front and keeps its 64 px place on
  Home; LG's Always Ready stays ON (turning it off made "off" a real power-off: slow start and
  the TV unreachable in standby); LumaTV's own keyboard is on once its TV check passes, LG's
  maliit the fallback; cameras go ahead (lumashow-ha update through HACS, each release with his
  OK); the video-plane wallpaper is installed and switched on if its TV check passes; the app
  switcher opens on a second Home press (the first press acts at once); picture-in-picture
  waits for a mockup. LumaTV's compositor goes live when the gate's safety and function checks
  pass; hitches nobody would notice go on the Optimisation list instead of blocking.

## Open decisions

None.

## After LumaTV

- LumaGame's native OpenNOW-based GFN and local-streaming work follows the
  [shared gaming contract and execution plan](lumagame-gaming-features.md#resume-here-near-native-streaming-performance)
  (2026-11-09). Lowest practical button-to-light latency at high image quality
  takes priority over additional gaming features: qualify measurements,
  reduce frame waiting, optimise LG presentation, tune cloud/local profiles,
  then qualify VRR and 144 Hz. The GameSir Cyclone v2 uses its USB wireless
  dongle directly in the TV; the native input reader already bypasses the UI
  frame loop. Earlier 500 reports/s is report cadence, not physical latency.
  The 4K120 HEVC Main10 HDR10 80 Mb/s clip test passed sustained feeding;
  physical gaming latency remains unmeasured. LG libraries may be adapted or
  replaced where measurement justifies it: internal VRR and 144 Hz have
  firmware leads, not working-mode guarantees, and decoder 4:4:4 hardware
  support remains unresolved. The app retains LumaTV's Lucent UI rather than
  OpenNOW's Qt UI. The older October research notes remain historical
  evidence, not current capability ceilings or standing TV-test approval.
- Rust rewrites of background services, parked until after LumaTV (Nitin,
  2026-11-12); each goes ahead only where a measurement on the set shows the gain.
  (The Beszel agent is done: `helper/beszel-native`, docs/plugins/beszel.md.)
  - `ss.apiadapter`: after the sysbus repair it takes 0.067 % of a core in the
    screensaver (21.4 % before), so a replacement is not needed at today's load.
    The interfaces it serves: `docs/research/lg-apiadapter-interfaces.md`.
  - The LG screens still drawn by LG's processes (SURFACES.md).
