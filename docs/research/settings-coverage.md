# LG settings coverage: every item, and where LumaTV has it

Goal (Nitin, 2026-10-25): every item of LG's Settings app, even the rarely used ones, and LG's other settings menus, is covered by LumaTV's own Settings, so LG's Settings app (`com.palm.app.settings`, about 93 MB while open) never has to open. One emergency row, "Open LG Settings", stays in System.

## Resume here

Inventory done: 289 groups of LG items: 45 covered, 147 built, 0 to build, 97 cannot (the count is the status column of the tables below).

Built and pushed: every LG menu. Accessibility, Time & power, Bluetooth (speakers with the playback option, volume, sound balance and positions, controllers), Join Network and IP Settings, TV Name, IPv6, HDMI settings, Delete Connection History, Picture (all tabs, Fine Tune, White Balance, Video Range, Minimum Brightness, HDMI Signalling), Sound (Sound out chooser, Equalizer, HDMI input audio, the rest), System › Language & location, Safety (state only), Support (TV info, update state, privacy with Live Plus, App Permissions and Delete My Personal Information, self-diagnosis, memory, reset behind LG's PIN prompt), Channels (the keys), Always Ready, AI Recommendation, Extend Pressing Time, OLED care, Home Settings, the screen saver's two rows, Emergency Information.

What LG's Settings opens as apps of their own (Channel Tuning and the Channel Manager, the wizards, the Game Optimizer) stays behind the single "Open LG settings" row on System and the rail's last row.

Not run on the set: nothing on these pages has run on the TV. The offline TV (`tests/qmlhost/stubs/WebOSServices`: `LgDesc.js` the TV's own descriptions, `FakeCoverage.js` and `FakeMore.js` the values and services) answers as LG's own screens read it; a pair of matching connected speakers is a test variant (`btaudiosrc/fake/speakers`, answered only by the stub); the calls that change something (a reset, a PIN prompt, the ad service, the language, a permission, the connection history, a speaker's position) are the ones LG's bundle makes, with their names and parameters.

Read on the set (read-only, 2026-10-26; the replies are in `docs/research/round9/r11-2026-10-26/settings-rest4-reads.txt`): `system.supportATSC3tuner` is false, so the NEXTGEN TV rows (NEXTGEN TV Description, Amplify Dialogue and its gain, NEXTGEN TV Mode, the two Interactive Service switches, Emergency Information) wait for it and are not on this TV, as in LG's own Settings. `profile.list` has no `usbSoundOutput`, so there is no USB Device row. `system.supportBluetoothFeatures` lists `remoteapp` and `btsoundsink`, so both conditional calls of Delete Connection History apply. `ppm queryPermissions` answers only LG's own `{subscribe: true}` (an empty request is refused with errorCode 8006). `btaudiosrc/surround getVolumeBalancing` answers 1012 with no speaker connected. `connectionmanager getStatus` carries `isInternetConnectionAvailable`. `getSoundCardsState` answers an empty list. `option.cameraResourcePermission` is a list of `{appId, appTitle, permissions: [{resource: camera or mic, permission}]}` (Web Browser and Camera here). Not yet looked at on the screen: every page (TvRound11's walk, nothing pressed).

How a page is made (read `settings/Choice.js`, `PageSound.qml`, `PageSupport.qml`): a row names LG's key (`C.seg`, `C.choice`, `C.range`, `R.toggle`), its list or range comes from the TV's description; a child page is added to `settings/Children.js`; probes are in `tests/test_settings_coverage.py` (one host run answers them all) and scenes in `tests/qmlhost/scenes_settings_coverage.py` (`python3 tests/qmlhost/scenes.py --only <names> --theme both --audit`).

Next: deploy the package (the one on the set, 3c8857a, is older than the fixes after it: App Permissions' `{subscribe: true}`, the NEXTGEN TV rows waiting for the tuner, Just Scan per input), then the look-only TV check, nothing pressed. The rail was walked 2026-10-26 (Picture, Sound, Inputs & devices, Network, Ambient light, Home & look, Remote & pointer, AI access, System); not yet looked at: Fine Tune, White Balance, HDMI Signalling, the Support tabs, Safety, Privacy (App Permissions, Delete My Personal Information), and Picture > Mode with an HDMI input in front (Just Scan shows its value). A row that turns out not to be possible moves to `cannot` with the reason the TV gave.

Look-only walk (2026-10-26 20:48): not run. The slot was stopped at the owner's request before it started; Fine Tune, White Balance, HDMI Signalling, the Support tabs, Safety, Privacy and Just Scan with an HDMI input in front are still not looked at, and no page has image paths yet.

Look-only walk (2026-10-27 15:55-16:04 EDT, `9efedab` on the set, LG's compositor): images in `docs/research/settings-ux/tv-walk-2026-10-27/` (960x540). Keys were D-pad, OK on navigation rows only; no value was changed (picture mode `filmMaker` before, after the Picture pages and at the end; the Motion Eye Care and AI access segments' underlines unchanged after the focus passed over them). Looked at each image for overlap, cut text, wrong values and empty pages:

| Page | Image | Result |
|---|---|---|
| Picture > Mode (no input open: Just Scan, Aspect ratio read "No input open", Minimum Brightness "Energy saving is not Auto") | `picture-mode.png` | OK |
| Picture > Brightness (Video Range dimmed "Not available now") | `picture-brightness.png`, `picture-brightness-eye-care-after.png` | OK |
| Picture > Colour (Fine Tune and White Balance rows with chevrons) | `picture-colour.png` | OK; INFO: the tab and rows say "Colour", Color Temperature, Color Gamut and Color Adjustment keep LG's "Color" |
| Picture > Clarity, Motion, Expert | `picture-clarity.png`, `picture-motion.png`, `picture-expert.png` | OK |
| Picture > Fine Tune | `picture-fine-tune.png` | OK; INFO: the four rows each repeat the second line "Set Color Adjustment to User" |
| Picture > White Balance | `picture-white-balance.png` | OK |
| Picture > Expert > HDMI Signalling | `picture-hdmi-signalling.png` | OK (no input: every row "Not available now" with its AUTO or V2 value) |
| System > General, Safety | `system-safety.png` | OK (state only; Lock System, TV Program Locks, Movie Lock, Input Locks Off) |
| System > About, Support > TV info, Update, Privacy, Tools | `system-about.png`, `support-tv-info.png`, `support-update.png`, `support-privacy.png`, `support-tools.png` | OK; the TV info list is longer than the pane and shows a scroll mark, not scrolled; App Permissions and Delete My Personal Information are rows on Privacy (their own pages not opened) |
| Sound > Output | `sound-output.png` | OK (Receiver volume 53, Sound mode "Standard" dimmed "Not used with the receiver") |
| Inputs & devices > Inputs | `inputs-and-devices.png` | OK |
| Home & look > Look, Standby (the page with the segmented controls) | `home-look-look.png`, `home-look-standby.png` | OK |
| Remote & pointer > Pointer | `remote-pointer.png` | OK |
| AI access | `ai-access.png` | OK |
| Network > Wi-Fi (second pass, 16:08) | `network-wifi.png` | OK (Wi-Fi "Not connected", IP 192.168.1.242: the set is wired) |
| Ambient light > Light | `ambient-light.png` | OK |
| Sound > Devices tab | `sound-devices.png` | OK; this tab holds the HDMI input audio format, LG Sound Sync, TV Sound Mode Share and DTV Audio Setting, not Bluetooth speakers |
| Sound > Output > Sound out chooser | `sound-out-chooser.png` | OK; eight outputs, HDMI(ARC) Device ticked, no Bluetooth entry (no speaker paired) |
| Support > Reset | `support-reset.png` | OK (Reset All and Reset All Except Network Settings in the danger colour, not pressed) |

No defect found on the pages looked at. **Not looked at:** Just Scan with an HDMI input in front, a Bluetooth Speakers page (the Sound out chooser lists none; [INFERENCE] it needs a paired speaker), App Permissions and Delete My Personal Information (rows on Privacy, pages not opened), a Home Assistant page. A mistyped key sequence once took the focus to the rail's "More in LG settings" row and launched LG's Settings app (`com.palm.app.settings`, pid 9599); it was closed through SAM within a minute and nothing in it was pressed.

## Sources

- LG's Settings bundle `research/lgsettings/main.js`, read with a JavaScript parser: the router table `rV` and the per-category panel maps give the menu tree, each panel's components give the items, the `BH(...)`/`RH(...)` reads and `changeSetting` writes give the keys, and its `qH` tables give the value names.
- The TV's own answers: `getSystemSettingDesc` for 834 keys of 13 categories on the owner's OLED65C4 (webOS 24, USA), read only, 2026-10-25. "TV answers" lists the values LG's own screen offers for the key (or its range and step). "hidden now" is `ui.visible: false` at the time of the read; some rows are state dependent (HDR-only rows are hidden while an SDR picture plays), the rest LG never shows on this set. "no description" means the TV has the key but no description of it, or no key at all.
- Quick Settings: the QML on the TV (`uiinv/qml/QuickSettings`, its `Constants.js` and controllers).
- Luna methods: the `service` and `method` pairs the bundle calls. `com.webos.surfacemanager`, the identity the compositor calls as, has the `all` permission group and may call any `com.webos.*`, `com.palm.*` or `com.lge.*` service (`client-permissions.d` and its role file on the TV); how each service answers to it has not been read.
- LG's names are the labels used in LumaTV. Current values are not recorded here; the secrets (the lock PIN, the Wi-Fi password, account data) are never read.

## Status

- `covered`: LumaTV has it today.
- `build`: to be built in the page named in the LumaTV column (`built` once it is, with the commit in the changelog).
- `cannot: why`: not possible or not wanted, with the reason. These are also the rows LG's own Settings still has to serve, through the emergency row.

## Build order

Most often used first: captions and Accessibility, Time & power (timers, auto off, clock), Bluetooth pairing, Network (join and IP: at the remote only), HDMI settings, Picture expert (Clarity, Brightness, Colour, white balance), Sound output and Advanced, Language and location, Support (TV information, software update, diagnosis, privacy, reset), Safety (PIN and locks), Channels, and the remaining one-off rows (Always Ready, extended press time, AI recommendation).

## Rules the new rows follow

- LG's category, key and value names only; a value the TV does not list is refused (the offline service stub refuses it the same way). Value lists and ranges come from the TV's description, not from a table of guesses.
- A row shows LG's name and its value. A second line carries state only; what a setting does goes behind the row's help.
- Reset, software update, the lock PIN, deleting personal information and network changes are done at the remote, behind the existing confirm question (danger style where it destroys). The PIN is typed into LG's own prompt (`com.webos.notification createPincodePrompt`); LumaTV acts on its yes or no and never sees the digits.
- Nothing here is added to the helper, the AI access tools or the MCP: an assistant can press the media keys and open apps, and can reach no Settings row.

## Picture

### Picture (top level)

| LG item | Setting or luna method | TV answers | LumaTV | Status |
|---|---|---|---|---|
| Select Mode | picture.pictureMode | personalized, vivid, normal, eco, cinema, sports, game, filmMaker, expert1, expert2 | Picture › Mode (cards) | covered — HDR and Dolby Vision signals use the hdr*/dolbyHdr* names the TV lists for them; the cards write the SDR names only |
| Display Type | option.displayType | no description | - | cannot: the TV answers no such key (monitor and signage models) |
| Personalized Picture Wizard | luna app com.webos.app.picturewizard |  | - | cannot: LG's own image-survey app; the result lands in `picture.pictureMode` personalized |
| Aspect Ratio: 16:9, Original, 4:3 | aspectRatio.arcPerApp (per app_id) | no description | Picture › Mode | covered |
| Aspect Ratio: Vertical Zoom, 4-Way Zoom | aspectRatio.arcPerApp + aspectRatio.vertZoomVRatio, vertZoomVPosition, allDirZoomHRatio, allDirZoomVRatio, allDirZoomHPosition, allDirZoomVPosition | no description | - | cannot: the TV publishes no limits for the zoom ratios (no description) and LG's panel is a live adjustment over the picture; left to LG's own screen |
| Just Scan | aspectRatio.justScan | on, off | Picture › Mode | built — per input, read and written with the app's id as LG's own read does (the owner's TV answered nothing to a read without one, so the row said TV not answering); with Home in front it says No input open |

### Advanced Settings › Brightness

| LG item | Setting or luna method | TV answers | LumaTV | Status |
|---|---|---|---|---|
| OLED Pixel Brightness | picture.backlight | 0 to 100 | Picture › Mode, Brightness | covered |
| Adjust Contrast | picture.contrast | 0 to 100 | Picture › Brightness | covered |
| Screen Brightness | picture.brightness | 0 to 100 | Picture › Brightness | covered |
| Auto Dynamic Contrast | picture.dynamicContrast | off, low, medium, high | Picture › Brightness | built |
| HGiG | picture.hgig | no description | - | cannot: the TV has no description of it on this set, so its values are unknown |
| Dynamic Tone Mapping | picture.hdrDynamicToneMapping, picture.DtmProfessional, picture.DtmMastering1k, DtmMastering4k, DtmMastering10k | on, off, HGIG; hidden now | Picture › Expert | built — HDR only: the TV hides it for an SDR picture |
| Expression Enhancer | picture.expressionEnhancer | off, detail, highlight; hidden now | Picture › Expert | built — the TV hides it on this set |
| Peak Brightness | picture.peakBrightness | off, low, medium, high | Picture › Brightness | built |
| Gamma (Adjust Brightness) | picture.gamma, picture.gammaLevel | low, medium, high1, high2 | Picture › Brightness | built — the TV's gamma list; the level step belongs to a gamma mode this TV does not list |
| FILMMAKER MODE Ambient Light | picture.filmmakerAmbientLight | no description | Picture › Mode | covered — the C4 answers no such key; the row stays out |
| Near Black Detail | picture.nearBlackDetail | -3 to 3; hidden now | Picture › Brightness | built — HDR only: the TV hides it for an SDR picture |
| Video Range (Black Level) | picture.blackLevel | auto, low, high | Picture › Brightness | built — LG's Auto, Limited and Full; the TV said inactive for the picture in front |
| LED Local Dimming | picture.localDimming | off, low, medium, high; hidden now | - | cannot: edge-lit LCD only; the C4's panel is OLED, LG hides it |
| Motion Eye Care | picture.motionEyeCare | off, on | Picture › Brightness | built |

### Advanced Settings › Color

| LG item | Setting or luna method | TV answers | LumaTV | Status |
|---|---|---|---|---|
| Color Depth | picture.color | 0 to 100 | Picture › Colour | covered |
| Tint | picture.tint | -50 to 50 | Picture › Colour | covered |
| Color Gamut | picture.colorGamut | auto, native, dynamic, adobeRGB | Picture › Colour | built |
| Fine Tune: Color Adjustment | picture.dynamicColor | off, low, medium, high, user | Picture › Colour (Color Adjustment) | built |
| Fine Tune: Select Color, Adjust Saturation, Adjust Tint (hue), Adjust Luminance | picture.colorManagementColorSystem, colorManagementSaturation*, colorManagementHue*, colorManagementLuminance* (Red, Green, Blue, Cyan, Magenta, Yellow) | red, green, blue, cyan, magenta, yellow | Picture › Colour › Fine Tune | built — answers only while Color Adjustment is User, as LG's; the rows follow the colour chosen |
| Fine Tune: Reset | luna settingsservice resetSystemSettings (the colorManagement* keys) |  | Picture › Colour › Fine Tune | built — asks first, danger style; sends the keys the TV lists in `keyListForCopyCms`; not run on the set |
| White Balance: Color Temperature | picture.colorTemperature | -50 to 50 | Picture › Colour (Color Temperature) | built |
| White Balance: Method, Point, Signal Level, Code Value | picture.whiteBalanceMethod (2, 10, 22 point), whiteBalancePoint, whiteBalanceIre, whiteBalanceIre10pt, whiteBalanceCodeValue | 2, 10, 22 | Picture › Colour › White balance | built — the Method choice, Point for 2 points, the level stepper for 10 and 22; Code Value is a test-pattern drive LG hides on this set, so it is left out |
| White Balance: Luminance, Red, Green, Blue | picture.whiteBalanceLuminance, whiteBalanceRed/Green/Blue (22 values), whiteBalanceRed10pt/Green10pt/Blue10pt, whiteBalanceRedGain/GreenGain/BlueGain, whiteBalanceRedOffset/GreenOffset/BlueOffset, adjustingLuminance | 50 to 500 | Picture › Colour › White balance | built — a list key is sent whole with the one level's number changed, with `pictureSettingModified`, as LG's row does; not run on the set |
| White Balance: Reset | luna settingsservice resetSystemSettings (whiteBalance* keys) |  | Picture › Colour › White balance | built — asks first, danger style; sends the keys the TV lists in `keyListForCopyWb`; not run on the set |

### Advanced Settings › Clarity

| LG item | Setting or luna method | TV answers | LumaTV | Status |
|---|---|---|---|---|
| Adjust Sharpness | picture.sharpness | 0 to 50 | Picture › Clarity | covered |
| Super Resolution | picture.superResolution | off, low, medium, high | Picture › Clarity | built |
| Noise Reduction | picture.noiseReduction | off, low, medium, high, auto | Picture › Clarity | built |
| MPEG Noise Reduction | picture.mpegNoiseReduction | off, low, medium, high, auto | Picture › Clarity | built |
| Smooth Gradation | picture.smoothGradation | off, low, medium, high | Picture › Clarity | built |
| Real Cinema | picture.realCinema | on, off | Picture › Clarity | built |
| TruMotion (Off, Natural, Smooth, Clear / Cinema Clear, User) | picture.truMotionMode | no description | Picture › Motion | built — the TV's own list for the input in front |
| TruMotion: De-Judder, De-Blur (User mode) | picture.truMotionJudder, picture.truMotionBlur | 0 to 10 | Picture › Motion | built — offered when TruMotion is User Selection |
| OLED Motion Pro | picture.motionPro (on, off; LG's radio form picture.motionProOLED is hidden on this set) | on, off | Picture › Motion | built |
| Precision Detail | picture.dolbyPrecisionDetail | on, off; hidden now | Picture › Clarity | built — Dolby Vision only: the TV hides it otherwise |

### Advanced Settings › other items

| LG item | Setting or luna method | TV answers | LumaTV | Status |
|---|---|---|---|---|
| Response Time | picture.responseTime | no description | - | cannot: the TV answers no such key (monitor models only) |
| Precision HDR Master Pro | picture.precisionHdrMasterPro | no description | - | cannot: the TV has no description of it on this set, so its values are unknown |
| FILMMAKER MODE Auto Start | picture.filmMakerMode | on, off | Picture › Expert (Filmmaker Auto Start) | built |
| Reduce Blue Light | picture.eyeComfortMode | on, off | Picture › Brightness | covered — LumaTV's row is named Eye comfort |
| DR Mode (Demand Response) | picture.demandResponse | on, off; hidden now | - | cannot: utility demand-response programme; LG hides it on this set |
| Apply to All Inputs | picture.applyToAllInput | picture, done | Picture › Expert | built — asks first |
| Reset (the picture mode's settings) | luna settingsservice resetSystemSettings (category picture, current mode) |  | Picture › Expert | built — the service call is LG's resetSystemSettings with the input and mode; not run on the set |

### General › AI Service (picture)

| LG item | Setting or luna method | TV answers | LumaTV | Status |
|---|---|---|---|---|
| AI Picture Pro | aiPicture.ai_Picture | on, off | Picture › Mode | covered |
| AI Brightness Settings | aiPicture.ai_Brightness | on, off | - | cannot: the helper holds it off in every mode (`helper/app/src/lgai.rs`); no row |
| AI Genre Selection | aiPicture.ai_Genre | on, off | Picture › Expert | covered — named AI genre selection |

### Hidden: HDMI Signalling Override (a key sequence on Select Mode)

| LG item | Setting or luna method | TV answers | LumaTV | Status |
|---|---|---|---|---|
| Colorimetry, EOTF, Mastering Color, Mastering Peak, MaxCLL, MaxFALL, Dolby Vision VSVDB version, Reset | other.colorimetry, eotf, masteringColor, masteringPeak, maxCLL, maxFALL, dolbyVSVDBVer | auto, bt709, bt601, bt2020, p3D65 | Picture › Expert › HDMI Signalling | built — LG's hidden panel as a page of seven choices on the TV's own lists, in LG's names, and a Reset that asks and sends the seven keys to `resetSystemSettings`; the TV answers them only for an HDMI picture; not run on the set |
| RGBW Dot Pattern (factory) | picture.RGBWDotPatternOnOff, RGBWDotPatternMax, RGBWDotPatternMin | on, off | - | cannot: factory panel test, LG hides it from owners |

## Sound

### Sound (top level)

| LG item | Setting or luna method | TV answers | LumaTV | Status |
|---|---|---|---|---|
| Select Mode | sound.soundMode (dimension soundOutput) | aiSoundPlus, aiSound, standard, movie, news, sports, music, game | Sound › Mode | covered — AI Sound Pro, Standard, Cinema, Clear Voice Pro, Sports, Music, Game; the others (AI Sound, Bass Blast, Personalized) follow the TV's list |
| Personalized Sound Wizard | luna app com.webos.app.soundwizard |  | - | cannot: LG's own listening-test app |
| Sound Out (all choices below) | sound.soundOutput | tv_speaker, tv_speakerbar, external_optical, external_arc, bt_soundbar, wisa_speaker, mobile_phone, lineout, builtin_soundbar, headphone, bt_audio, tv_external_speaker, tv_speaker_headphone, tv_speaker_bluetooth (+6) | Sound › Output (Sound out) | built — LG's chooser on the TV's own list, in LG's names; Bluetooth and USB are not in it (Bluetooth Speakers pairs them) |
| Use TV Speaker | sound.soundOutput tv_speaker | as above | Sound › Output (Sound out) | built |
| Use Wired Speaker: Optical Out Device | sound.soundOutput external_optical | as above | Sound › Output (Sound out) | built |
| Use Wired Speaker: HDMI (ARC) Device | sound.soundOutput external_arc | as above | Sound › Output (Sound out, Receiver) | built |
| Use Wired Speaker: Audio Out Device (line out) | sound.soundOutput lineout | as above | Sound › Output (Sound out) | built |
| Use Wired Speaker: Wired Headphones | sound.soundOutput headphone | as above | Sound › Output (Sound out) | built |
| Use Wired Speaker: USB Device | sound.soundOutput usb_speaker; luna com.webos.service.audio setSoundOutput {soundOutput, cardNumber}, com.webos.service.audio/tv getSoundCardsState | as above | Sound › Output › USB Device | built — a row on the Output tab where the TV's config `profile.list` has usbSoundOutput, as LG shows it, and a list of the sound cards (`soundCards`: number, name, playbackState) where OK picks one with `setSoundOutput`; not run on the set, and the owner's `profile.list` has no usbSoundOutput, so the row is not there |
| Use Wireless Speaker: Bluetooth Device | sound.soundOutput bt_soundbar; luna com.webos.service.btaudiosrc getPairedDevices, getDeviceStatus, startDiscovery, connect, disconnect, removePairedDevice, onDeviceSelectionMenu | tv_speaker, tv_speakerbar, external_optical, external_arc, bt_soundbar, wisa_speaker, mobile_phone, lineout, builtin_soundbar, headphone, bt_audio, tv_external_speaker, tv_speaker_headphone, tv_speaker_bluetooth (+6) | Sound › Output › Bluetooth Speakers | built |
| Bluetooth: Speaker Connection Settings (1 or 2 devices) | sound.deviceCntOfBtGeneral (singleConnection, multiConnection) | singleConnection, dualConnection | Sound › Output › Bluetooth Speakers | built |
| Bluetooth: Bluetooth Speaker Volume | luna com.webos.service.btaudiosrc getDeviceVolume |  | Sound › Output › Bluetooth Speakers | built — the volume keys move it; LG has no separate row on this set |
| Use Wireless Speaker: LG WOWCAST Device | sound.soundOutput wow_cast; luna com.webos.service.wowplay startDiscovery, p2pSearch, p2pDisconnect, removePairedDevice | tv_speaker, tv_speakerbar, external_optical, external_arc, bt_soundbar, wisa_speaker, mobile_phone, lineout, builtin_soundbar, headphone, bt_audio, tv_external_speaker, tv_speaker_headphone, tv_speaker_bluetooth (+6) | - | cannot: LG WOWCAST dongle protocol (Wi-Fi Direct); the TV lists no paired device |
| Use Wireless Speaker: WiSA Speakers | sound.soundOutput wisa_speaker, sound.wisaSpeakerChannelType; luna com.webos.service.wisa searchSpeaker, setSpeakerType, deleteOneSpeaker, setLogVolumeTrim, soundTestOneSpeaker | tv_speaker, tv_speakerbar, external_optical, external_arc, bt_soundbar, wisa_speaker, mobile_phone, lineout, builtin_soundbar, headphone, bt_audio, tv_external_speaker, tv_speaker_headphone, tv_speaker_bluetooth (+6) | - | cannot: needs the WiSA dongle the C4 does not have; LG hides it |
| Use Wireless Speaker: Mobile Device | sound.soundOutput mobile_phone; luna com.webos.service.soundshare getStreamOutStatus | tv_speaker, tv_speakerbar, external_optical, external_arc, bt_soundbar, wisa_speaker, mobile_phone, lineout, builtin_soundbar, headphone, bt_audio, tv_external_speaker, tv_speaker_headphone, tv_speaker_bluetooth (+6) | - | cannot: LG ThinQ phone link; the TV answers no paired phone |
| Use External Speakers with TV Speaker | sound.soundOutput tv_speaker_external_arc, tv_external_speaker (optical), tv_speaker_headphone, tv_speaker_bluetooth, tv_speaker_wow_cast | as above | Sound › Output (Sound out, TV speakers too) | built — the HDMI (ARC), optical and headphone pairings; the Bluetooth pairing needs Bluetooth Speakers |
| Bluetooth Device + TV Speaker: Playback Option, Bluetooth Speaker Volume | sound.bluetoothMode (surroundMode, speakerMode), luna com.webos.service.btaudiosrc/surround getVolumeBalancing, setVolumeBalancing {tvspeaker_bluetooth} | surroundMode, speakerMode | Sound › Output › Bluetooth Speakers | built — LG's names (Surround Effect, Simultaneous Sound Out) and 0 to 10; the option is dimmed until a speaker is connected and while a hearing aid uses Bluetooth, the volume shows only then; the delay is Match screen and sound; not run on the set |
| Bluetooth Device + TV Speaker: Sound Balance, Speaker positions | luna com.webos.service.btaudiosrc/surround setVolumeBalancing {bluetooth_left_right}, com.webos.service.btaudiosrc setChannel |  | Sound › Output › Bluetooth Speakers | built — Sound Balance (0 to 10, shown as Left n / Right n) is for two connected speakers of one model that both answer over AVRCP (`getPairedDevices`: avrcpSupported, avrcpConnected, the name's model before "(" or "_"), read back with `getVolumeBalancing`; Position is a row on each connected speaker's page, live with Bluetooth Device + TV Speaker, and offers Left and Right or Front and Rear as LG does (`setChannel {address, from, to}` from LG's bundle, `SpeakerSoundItemPanel`), asking before Left and Right swap; not run on the set; layout audit fixes (shared): section heads (Registered / Connectable Devices) grow with the text and read in `ink2` on the light glass, a disabled row's detail and value read at the row's full ink, and the danger label (Delete Device) uses `Lu.dangerInk`; all pass at 100 % and 200 %, dark and light. TV check: at 200 % text no row touches a section head, the heads read in the light theme, and Delete Device is legible in both themes |
| Bluetooth Surround Setup / Reset Settings | luna app com.webos.app.btsurroundautotuning; luna com.webos.service.btaudiosrc/surround notifyEvent |  | - | cannot: LG's surround auto-tuning app (microphone sweep) |
| Soundbar App | sound.blegattSoundbar; luna app com.webos.app.soundbar-setting | hidden now | - | cannot: LG soundbar's own app; the Denon is driven by the receiver page |

### Advanced Settings

| LG item | Setting or luna method | TV answers | LumaTV | Status |
|---|---|---|---|---|
| Dolby Atmos | sound.supportATMOS | on, off | Sound › Advanced | built — LG dims it unless the TV or the receiver plays; the TV said inactive on the receiver |
| Balance | sound.audioBalance | -50 to 50 | Sound › Advanced | covered — dimmed unless the TV's speakers play, as LG's |
| Equalizer | sound.userEqualizer, sound.userEqualizerValues (five bands, 100 Hz to 10 kHz), sound.soundModeModified | on, off; -10 to 10 | Sound › Advanced › Equalizer | built — Standard mode and the TV's speakers, as LG's |
| Apply to All Inputs | sound.applyToAllInputSSM | sound, done | Sound › Advanced | built — asks first |
| Reset (the sound mode's settings) | luna settingsservice resetSystemSettings (category sound, keys audioBalance, userEqualizerValues, soundModeModified; game: gameTVEqualizer, gameTVEqualizer10band) |  | Sound › Advanced | built — asks first, danger style; LG offers it in Standard mode (any mode but Personalized where the TV has the wizard); not run on the set |
| Broadcasting on Auracast | sound.auracast; luna app com.webos.app.leaudio | on, off; hidden now | - | cannot: Auracast broadcast runs in LG's LE Audio app |
| Installation Type | sound.tvSetupConfiguration | stand, wall_mount | Sound › Advanced | built — dimmed unless the TV's speakers play |
| Automatic Volume Adjustment | sound.autoVolume | on, off | Sound › Advanced | covered |
| DTV Audio Setting | sound.digitalAudioPriority | mpeg, dolbyDigital, dobyDigitalPlus, heAaC, auto | Sound › Devices | built — LG shows it on DVB sets only; the offline TV and this one answer it, so it shows |
| Match Screen and Sound (AV Sync) | sound.avSync (on, off), sound.avSyncSpeaker, avSyncSpdif, avSyncWisa, avSyncBtSurround, sound.avSyncBypassInput | on, off | Sound › Output | built — the Delay bypass switch holds the delay slider, as LG's |
| Select HDMI Input Audio Format | sound.inputAudioFormatHDMI1..4 (bitstream, pcm), inputAudioFormatDP1, DP2, USBC1, USBC2 | bitstream, pcm | Sound › Devices › HDMI input audio | built — the rows the TV shows; the TV said inactive on the receiver |
| TV Sound Mode Share | sound.soundAlive | on, off | Sound › Devices | built — dimmed unless the sound goes over HDMI (ARC) |
| LG Sound Sync | sound.lgSoundSync | on, off | Sound › Devices | built — dimmed unless the optical out plays |
| Digital Sound Output | sound.soundOutputDigital | pcm, auto, passThrough | Sound › Output | covered |
| eARC Support | sound.eArcSupport | on, off; hidden now | Sound › Devices | built — the TV hides it on this set, so the row is left out |

### General › AI Service (sound)

| LG item | Setting or luna method | TV answers | LumaTV | Status |
|---|---|---|---|---|
| AI Sound Pro / AI Sound | sound.soundMode aiSoundPlus, aiSound | aiSoundPlus, aiSound, standard, movie, news, sports, music, game | Sound › Mode | covered |
| AI Acoustic Tuning | sound.magicSpaceSound; luna app com.webos.app.onetouchsoundtuning | off, standard, bass, treble | - | cannot: needs the Magic Remote's microphone sweep in LG's tuning app; the stored result's switch is to build as the AI acoustic tuning row |
| AI Acoustic Tuning Options | sound.magicSpaceSound | off, standard, bass, treble | Sound › Advanced | built — dimmed unless the TV's speakers play |

### Other sound items LG places elsewhere

| LG item | Setting or luna method | TV answers | LumaTV | Status |
|---|---|---|---|---|
| TV Power Sound Volume | general.tvOnSound | off, veryLow, low, medium, high, veryHigh | Sound › Advanced | built |
| Device Power Sound (Accessibility) | sound.tvPowerSound | on, off | System › Accessibility › Audio options | built |
| Clear Voice, Game TV Equalizer, Sliding Speaker, Bluetooth Speaker Mode | sound.clearVoice, sound.gameTVEqualizer, sound.slidingSpeaker, sound.btSpeakerMode | off, level1, level2, level3 | - | cannot: not in LG's menu on this model (no description visible or the hardware is absent) |

## General

### Accessibility

| LG item | Setting or luna method | TV answers | LumaTV | Status |
|---|---|---|---|---|
| Audio Guidance (on) | option.audioGuidance | on, off | System › Accessibility | covered |
| Audio Guidance: Speed, Volume, Pitch | option.audioGuidanceSpeed (verySlow..veryFast), option.audioGuidanceVolume (veryLow..veryHigh), option.audioGuidancePitch | veryFast, fast, medium, slow, verySlow | System › Accessibility › Audio Guidance | built |
| Audio Guidance: High-quality language pack | luna com.webos.service.tts installAdvancedLanguagePack, removeAdvancedLanguagePack, getAdvancedLanguagePackInstallStatus |  | - | cannot: a download of a voice pack through LG's server; no install progress can be shown offline |
| Audio Description | sound.audioDescription, sound.audioDescriptionVolume | on, off | System › Accessibility | built |
| Audio Description (ATSC 3.0) | sound.audioDescriptionAtsc30 | on, off | System › Accessibility | built — waits for the ATSC 3.0 tuner config, as LG's does; the owner's TV has none, so the row is not there |
| Video Description | sound.visualImpaired | on, off | System › Accessibility › Audio options | built |
| Audio Type, Additional Audio Selection | option.supplementaryAudio, option.additionalAudioSelection | off, audioDescription, spokenSubtitles, allType | System › Accessibility › Audio options | built |
| Amplify Dialogue (ATSC 3.0) | sound.dialogEnhancementAtsc30, sound.dialogEnhancementVolumeAtsc30 | on, off | System › Accessibility › Audio options | built — waits for the ATSC 3.0 tuner config, as LG's does; the owner's TV has none, so the rows are not there |
| Learn Remote Control | luna app com.webos.app.remotecontrolguide |  | - | cannot: a spoken button tour in LG's own app |
| Extend Pressing Time on Remote: Activate time for long press, Interval time for repeated actions | option.remoteSlowInput, option.longPressInterval (basic, 1.5 .. 5), option.repeatInterval (basic, .5 .. 5) | on, off | Remote & pointer › Keys | built — the switch holds the two time rows (the TV's own lists), as LG's |
| Device Power Sound | sound.tvPowerSound | on, off | System › Accessibility › Audio options | built |
| Screen Zoom | option.screenMagnification, option.adjustments | on, off | System › Accessibility | built |
| Listen simultaneously with a hearing aid | sound.hearingAid (off, bluetooth, external_arc) and cochlear implant | off, bluetooth, external_arc | System › Accessibility › Audio options | built |
| Sign Language Zoom | other.autoSLZoomWithObjectDetection (manual zoom is a live overlay) | on, off | System › Accessibility › Audio options | built — the automatic switch only; the manual overlay is a player feature |
| Sign Language Guide: on, Speed, Size, Position, Type, Update | option.signLanguageGuidance, signLanguageGuidanceSpeed, signLanguageGuidanceSize, signLanguageGuidancePosition, signLanguageGuidanceAvatarType; luna com.webos.service.signlanguageavatar setSignLanguageGuidance, setAvatar, requestUpdate | on, off; hidden now | - | cannot: the avatar is a system overlay that LG draws; no setting is visible on this set |
| Closed Caption (on) | caption.captionEnable | on, off | System › Accessibility | covered |
| Closed Caption: Analog Mode | caption.captionAnalog | cc1, cc2, cc3, cc4, t1, t2, t3, t4 | System › Accessibility › Closed Caption | built |
| Closed Caption: Digital Mode (HD mode) | caption.captionDigital (off, svc1..svc6) | off, svc1, svc2, svc3, svc4, svc5, svc6 | System › Accessibility › Closed Caption | built |
| Closed Caption: Digital Mode Option (Style, Size, Font, Text Color, Text Opacity, BG Color, BG Opacity, Edge Type, Edge Color, Window Color, Window Opacity) | caption.captionStyle, captionSize, captionFont, captionTextColor, captionTextOpacity, captionBgColor, captionBgOpacity, captionEdgeType, captionEdgeColor, captionWindowColor, captionWindowOpacity | auto, manual | System › Accessibility › Closed Caption (Text, Background tabs) | built |
| Closed Caption: NEXTGEN TV Mode | caption.digitalPlusCaptionLanguage | eng, spa, fre | System › Accessibility › Closed Caption | built — waits for the ATSC 3.0 tuner config, as LG's does; the owner's TV has none, so the row is not there |
| Closed Caption: Position Settings | caption.captionDigitalPosOption, caption608PosOption, luna com.webos.service.utp.subtitle getCaptionPosition | auto, manual, autoAi, splitDown16_9, splitUp16_9 | System › Accessibility › Closed Caption | built — Set by Program, Automatic and the separated positions; Manual needs LG's live placement tool |
| AI Caption (beta) | caption.aiCaptionEnable; luna com.webos.service.nais getQrCodeGenerationUrl | on, off; hidden now | System › Accessibility › Closed Caption | built — the switch, which the TV hides on this set; the phone QR step is not shown |
| Hard of Hearing | caption.hardOfHearing | on, off | System › Accessibility › Closed Caption | built |
| Subtitles (on, first and second language) | caption.captionEnable, option.subtitleLanguageFirst, option.subtitleLanguageSecond | on, off | System › Accessibility › Closed Caption (Subtitles tab) | built |
| Closed Caption Settings (Japan, Philippines) | caption.japanCaptionEnable, japanSuperImposeEnable, phlCaptionEnable, phlSuperImposeEnable | off, jpn, eng | - | cannot: broadcast standards of other countries; LG hides them on this set |
| Text with High Contrast | option.highContrast | on, off | System › Accessibility | built |
| Focus with High Contrast | option.focusEmphasis | on, off | System › Accessibility | built |
| Grayscale, Invert Colors | option.adjustments, option.highContrast, option.screenMagnification |  | System › Accessibility | built — LG's two switches change the same group of keys together; LumaTV writes the same key sets |

### Always Ready (LG: General › Always Ready)

| LG item | Setting or luna method | TV answers | LumaTV | Status |
|---|---|---|---|---|
| Always Ready (mode) | general.lifeOnScreenMode (off, lifeOnScreen, alwaysReady, allEnabled) | off, lifeOnScreen, alwaysReady, allEnabled | Home & look › Standby | built — on writes `allEnabled`, off asks first |
| Always Ready: Energy saving, Notification, On-timer, Motion sensor | option.lifeOnScreenEnergySaving, lifeOnScreenNotification, lifeOnScreenOnTimer, lifeOnScreenUsingMotionSensor | auto, off | Home & look › Standby | built — energy saving, notifications and the motion sensor; the on-timer is left out (the TV gives no list for it) |
| Always Ready: Wallpaper | luna com.webos.service.iotclient getAccountInfoList; option.homeWallPaper | opt1, opt2, opt3 | - | cannot: LG's wallpaper catalogue is a cloud service; LumaTV has its own Wallpaper |

### AI Service

| LG item | Setting or luna method | TV answers | LumaTV | Status |
|---|---|---|---|---|
| AI Recommendation: Who.Where.What? | option.broadcastInfoNoti | on, off; hidden now | Home & look › Home | built — the TV hides it on this set, so the row is left out |
| AI Recommendation: Smart Tips | general.aiNudge | on, off | Home & look › Home | built |
| AI Recommendation: Smart Tips in Settings | general.aiSettingsNudge | on, off | Home & look › Home | built |
| Voice Recognition Settings, Help | luna app com.webos.app.aiplatformsupport |  | - | cannot: LG ThinQ AI voice set-up; the mic key is LumaTV's own voice search |

### Simple Mode

| LG item | Setting or luna method | TV answers | LumaTV | Status |
|---|---|---|---|---|
| Simple Mode (Normal, Simple), Picture Plus, Sound Plus, Remote Pointer, Daily Reminder Alert | option.seniorMode; luna com.webos.service.systemprofile enableProfile, disableProfile, com.webos.service.tvpower/power2 reboot; option.pqPlus, option.soundPlus, general.remotePointer, general.lifeAlarm | general, simple; hidden now | - | cannot: switching restarts the TV into LG's own simple Home and removes LumaTV; a person restarts it at the remote |

### Game Optimizer

| LG item | Setting or luna method | TV answers | LumaTV | Status |
|---|---|---|---|---|
| Game Optimizer (genre, black stabilizer, VRR / G-Sync / FreeSync, ALLM, ...) | luna app com.webos.app.gameoptimizer; other.gameMode, other.gameGenre, other.freesyncOLEDHDMI1..4, other.qmsVrr, other.gameOptimizationDP2, other.darkMode |  | - | cannot: an app of LG's own; its names and layout are in that app, not in LG's Settings bundle, and the TV's descriptions give the keys and their values but no names; the Inputs row opens the app |

### Curvature, Lighting, Zero Connect, Shade, Battery (other LG models)

| LG item | Setting or luna method | TV answers | LumaTV | Status |
|---|---|---|---|---|
| Curvature Setting (Button, Return, Transition Sound) | option.curvature, option.restoreCurve, general.bendableSound; luna com.webos.service.rollingscreen changeCurve |  | - | cannot: bendable OLED models only; this panel is flat |
| Lighting Setting, Lighting Settings | other.lightingEnable, lightingMode, lightingBrightness, lightingColorMode, lightingTnativeMode, lightingTnativeBrightness, lightingAutoBrightness, soundSyncMode*, aodPictureSyncMode | on, off | - | cannot: rear light of lifestyle models; LumaTV's own Ambient light replaces it |
| Zero Connect Box Settings | general.wavBoxPosition, general.wavUpperLedFlag; luna com.webos.service.wirelessavcontroller | none, front, side, bottom | - | cannot: wireless-box models only |
| Transparent Mode Switch Settings | general.tnativeShadescreen, general.tnativeSound | shadePoweroff, shadePoweroffon, shadeOff | - | cannot: transparent-OLED model only |
| Battery, Low Power Mode | other.lowPowerMode; luna com.webos.service.tvbattery | on, off | - | cannot: battery models only |
| Set ID | option.setId, enableSetIdMenu | 1 to 99 | - | cannot: signage and hotel installs only; LG hides it |
| Use Provided Remote Only | option.remoteSetting (no key on this set); luna com.webos.service.micomservice setSpecialRemoconMode | no description | - | cannot: hotel and signage installs only |

### OLED Care

| LG item | Setting or luna method | TV answers | LumaTV | Status |
|---|---|---|---|---|
| Care Picture Settings | other.oledCareMode (off, comfortCare, cinemaCare, kidsCare), picture.erpUserConfirm | off, comfortCare, cinemaCare, kidsCare | System › OLED care | built — Off, Comfort Mode, Theater Mode and Kids Care Mode, LG's names |
| OLED Panel Care: Pixel Cleaning | picture.scheduledPixelCleaning; luna com.webos.service.oledepl setPixelRefresherMode | on, off | System › OLED care | built — turning it on asks first; the run starts when the TV is next turned off; not run on the set |
| OLED Panel Care: Screen Move | picture.screenShift | on, off | System › OLED care | covered |
| OLED Panel Care: Adjust Logo Brightness | picture.logoLuminanceAdjust (off, light, strong) | off, light, strong | System › OLED care | covered |
| OLED Panel Care: Care Recommendations | other.oledCareRecommendation | off, on | System › OLED care | built |
| Panel hours (TV Information › Total Power On Time) | luna com.webos.service.panelcontroller getPanelUsageTime |  | System › OLED care | covered |
| OLED Panel Settings | picture.oledPanelSettings | on, off | - | cannot: no screen of LG's uses it on this set |

### Usage Care (Family Care)

| LG item | Setting or luna method | TV answers | LumaTV | Status |
|---|---|---|---|---|
| Usage Care | luna app com.webos.app.familycare |  | - | cannot: LG account family service; needs a signed-in LG account and LG's cloud |

### Channels

| LG item | Setting or luna method | TV answers | LumaTV | Status |
|---|---|---|---|---|
| Channel Tuning & Settings (Auto Tuning, Manual Tuning) | luna app com.webos.app.channelsetting (behind LG's PIN prompt) |  | Inputs › Channels (the row that opens LG's channel screen) | cannot: the Settings bundle only launches LG's channel setting app; the scans are that app's, and the bundle has no tuning row or call |
| Channel Manager | luna app com.webos.app.channeledit |  | Inputs › Channels (the row that opens LG's channel screen) | cannot: the Settings bundle only launches LG's channel edit app; the list and its edits are that app's |
| Dual Mono | channel.dualMono |  | - | cannot: the key answers a list of the tuner's own audio channels only while a dual-mono program plays; no list to show |
| Multi Feed | channel.multiFeed |  | - | cannot: the TV answers no such key (broadcast-specific) |
| CI Information | luna com.webos.service.utp.channel/ci ... |  | - | cannot: needs a CAM card in the slot; none present |
| Save CAM Operator's Profile | channel.supportOperatorProfile | on, off; hidden now | - | cannot: CAM card only |
| Enter CI Password | lock.camPinCode | secret, not read | - | cannot: CAM card only |
| System Color (analog) | channel.analogSystemColor | multi, pal-m, pal-n, ntsc | Inputs › Channels | built — dimmed unless Live TV is in front, as LG's (this set has no analog tuner, so the row is dimmed) |
| Channel Scrolling Options | channel.autoscanChannelGroup | primary_channel, all_channel | Inputs › Channels | built — LG shows it only where `supportScanOption` is set; the TV's description decides here |
| Copy Channels (TV to USB, USB to TV) | luna com.webos.service.tvdataexchanger start |  | - | cannot: a USB transfer LG runs with its own progress and PIN prompt |
| HbbTV: Auto Start, Do Not Track, Distinctive ID, Reset ID, Delete Connection History, Multi Channel Audio, Third-Party Cookies | option.hbbTV, hbbTvDnt, hbbTvDeviceId, multiChannelAudio, thirdPartyCookie; luna com.webos.service.wampluggable.hbbtv resetDeviceId, resetDialConnection | on, off, onByUser, offByUser; hidden now | - | cannot: European broadcast standard; LG hides it in the USA |
| Interactive Service (Live TV, HDMI, ID reset) | option.interactive-service, interactive-service-hdmi, interactive-service-id; luna com.webos.service.cr resetAspectId | on, off, onByUser, offByUser | Inputs › Channels | built — the two switches write LG's `onByUser` and `offByUser` and wait for the ATSC 3.0 tuner config, as LG's do (the owner's TV has none, so they are not there); the ID reset (`cr resetAspectId`) is not offered |
| Signal Signing, Interactivity (DTVi), MHEG Guide, Data Service, Message, Hybridcast | channel.signingAtsc30, option.interactivity, option.mhegGuide, option.dataService, option.hybridCast | on, off | - | cannot: other countries' broadcast services; LG hides them |
| Remote Settings (channels on remote buttons) | luna app com.webos.app.channeledit target remoteSetting |  | - | cannot: LG's channel editor |
| Conditional Access module information | luna com.webos.service.nabs.cas |  | - | cannot: CAS card only |

### External Devices

| LG item | Setting or luna method | TV answers | LumaTV | Status |
|---|---|---|---|---|
| Connect Bluetooth Controller (keyboard, gamepad, mouse) | luna com.webos.service.bthidmanager requestDiscovery, subscribeDiscovery, requestConnect, getPairedDeviceLists, subscribeDevicesStatus, cancelDiscovery |  | Inputs › Devices › Bluetooth Devices | built |
| Bluetooth Controller Connection Status, Delete Device | luna com.webos.service.bthidmanager getPairedDeviceLists |  | Inputs › Devices › Bluetooth Devices | built |
| HDMI Settings: 4:4:4 Pass Through (per HDMI port) | other.444BypassHDMI1..4 (on, off), other.444BypassHDMINone | on, off; hidden now | Inputs › HDMI | built |
| HDMI Settings: Quick Media Switching | other.qmsVrr | off, on; hidden now | Inputs › HDMI | built |
| HDMI Settings: HDMI Deep Color | other.uhdDeepColor (off, 4k, 8k, auto; per gameInput) | off, 4k | Inputs › HDMI | built |
| HDMI Settings: SIMPLINK (HDMI-CEC) | other.simplinkEnable | on, off | Inputs › HDMI | covered |
| HDMI Settings: Dolby Vision PC | other.enableDolbyVisionPC | off, on | Inputs › HDMI | built |
| Input Compatibility Mode | other.inputCompatibilityMode | no description | - | cannot: the TV answers no such key |
| Auto Input Switch | other.autoInputSwitch | no description | - | cannot: the TV answers no such key (monitors only) |
| Universal Control Settings | luna com.webos.service.ics/blaster ...; option.irBlaster | 0 to 255 | - | cannot: the C4 has no IR blaster; LG hides it |
| TV On With Mobile: Turn on via Wi-Fi, via Bluetooth | network.wolwowlOnOff, network.bleAdvertisingOnOff | true, false | Network › Wi-Fi, Details | built — Wi-Fi switch exists in Network; Bluetooth one to build |
| Delete Connection History | luna com.webos.service.asc resetWoBLE, miracast deletePairedDeviceList, btaudiosnk removePairedDevices, ics/blaster deleteIPConnectionHistory, ftms removeBlockedDeviceList |  | Inputs › Devices | built — asks first (danger style), then the five calls LG's row makes; `asc` and `btaudiosnk` only where `system.supportBluetoothFeatures` lists remoteapp and btsoundsink; the button then says Done; not run on the set |

### System › Language

| LG item | Setting or luna method | TV answers | LumaTV | Status |
|---|---|---|---|---|
| Menu Language | option.menuLanguage, localeInfo (locales.UI), luna com.palm.systemservice setPreferences |  | System › Language & location | built — asks first (LG reloads its menus); writes `localeInfo` as LG's row does, UI, FMT and TV together with the keyboards; not run on the set |
| Audio Language (first, second) | sound.audioLanguageFirst, sound.audioLanguageSecond |  | System › Language & location | built — the first (AUD) from the TV's own list; the second is a DVB-only row LG hides on this set |
| Keyboard Languages | localeInfo.keyboards; luna com.palm.systemservice setPreferences |  | System › Language & location | built — English and the menu language's own stay on, as LG's |
| Teletext Languages (primary, secondary) | option.ttxLanguage1, option.ttxLanguage2 (the TV answers no such keys) | no description | - | cannot: teletext is not broadcast in the USA; LG hides it |

### System › Location

| LG item | Setting or luna method | TV answers | LumaTV | Status |
|---|---|---|---|---|
| Broadcast Country | option.country, time.timeZone; luna com.palm.systemservice setPreferences, com.webos.service.devicereset doReset | free text | - | cannot: changing it factory-resets the TV and deletes every channel; a person does that in LG's settings |
| LG Services Country | option.autoSmartServiceCountry; luna com.webos.service.sdx setCountrySettingByManual, setCountrySettingByAuto | on, off | System › Language & location | built — asks first; turning it on calls `sdx setCountrySettingByAuto` and turns the setting back off when the service finds no country, as LG's |
| Zip Code | option.zipcode; luna com.webos.service.sdx send |  | System › Language & location | built — five digits on the keyboard, written as `option.zipcode`; LG's lookup of the place name is not shown |
| Address, City, Weather Location | option.japanCitySelection, option.phlCitySelection; luna app com.webos.app.weatherlocation | free text; hidden now | - | cannot: Japan and Philippines only; the weather location is LumaTV's own widget setting |

### System › Time & Timers

| LG item | Setting or luna method | TV answers | LumaTV | Status |
|---|---|---|---|---|
| Set Automatically | time.autoClock (luna com.palm.systemservice setPreferences) | on, off | System › Time & power | built |
| Time, Date | luna com.palm.systemservice/time setSystemTime, getEffectiveBroadcastTime |  | System › Time & power › Time & Date | built — pickers; only while Set Automatically is off |
| Timezone, Custom Time Zone | time.timeZone, time.timeOffset, time.daylightSaving; luna com.palm.systemservice setPreferences | Offset | System › Time & power › Time & Date | built — the TV's own zone list for its country; Custom Time Zone (a UTC offset) is not offered |
| Sleep Timer | luna com.webos.service.tvReservationAgent/timer/sleep add, getRemainTime |  | System › Time & power | covered |
| Power On Timer: on, Time, Repeat, Input, Channel, Volume | time.onTimerEnable, onTimerHour, onTimerMinute, onTimerWeekday, onTimerSource, onTimerChannel, onTimerVolume | off, on | System › Time & power › Power On Timer | built — Live TV as the input needs a channel pick: the HDMI inputs only |
| Power Off Timer: on, Time, Repeat | time.offTimerEnable (offTimerFlag), offTimerHour, offTimerMinute, offTimerWeekday | off, on | System › Time & power › Power Off Timer | built |
| Auto Power Off after 4 Hours | time.autoOff2HourOnTimer | on, off | System › Time & power | built |

### Energy Saving

| LG item | Setting or luna method | TV answers | LumaTV | Status |
|---|---|---|---|---|
| Energy Saving Step | picture.energySaving (auto, off, min, med, max) | auto, off, min, med, max | Picture › Mode | covered |
| Minimum Brightness (Energy Saving) | picture.energySavingAutoMin | 0 to 10 | Picture › Mode | built — answers only while Energy Saving is Auto |
| Screen Off (turn off the picture, keep the sound) | option.screenOff |  | System › Time & power | built |
| No Signal Auto Off (15 minutes) | time.autoOff15Min, time.noSignalAutoOff | on, off | System › Time & power | covered |
| No Operation Auto Off | time.noOperationAutoOff (off, 3, 6, 12, 24) | off, 3, 6, 12, 24; hidden now | System › Time & power | covered — the TV hides it on this set |
| Auto Power Off | time.automaticStandBy (0, 2, 4, 6, 8) | 0, 2, 4, 6, 8; hidden now | System › Time & power | built — the TV hides it on this set, so the row is left out |
| DPM Auto Off (No Signal Standby) | time.dpmsAutoOff | on, off; hidden now | - | cannot: display-power-management for PC inputs; LG hides it on this set |

### System › Additional Settings

| LG item | Setting or luna method | TV answers | LumaTV | Status |
|---|---|---|---|---|
| Quick Start+ | option.quickStartMode | on, off | System › Time & power | covered |
| Home Settings: Power On Screen | general.homeAutoLaunch, general.selectedInputApp, general.checkHomeAutoLaunchValue | on, off | Home & look › Home | built — Home or Recent Input, written as LG's row writes it (`homeAutoLaunch` on or off, `selectedInputApp` off, `checkHomeAutoLaunchValue` user); not run on the set |
| Home Settings: Home Promotion, Content Recommendation | general.homePromotion, other.contentRecommendation | on, off | Home & look › Home | built — two switches |
| Home Settings: Wallpaper | option.homeWallPaper | opt1, opt2, opt3 | - | cannot: LumaTV Home has its own wallpaper (Home & look › Look) |
| Home Animation | general.homeEffect | on, off; hidden now | - | cannot: LG Home's motion; LumaTV Home has its own motion settings |
| Standby Light | option.standByLight | on, off | - | cannot: the C4 has no standby light; LG hides it |
| Screen Saver Settings: Screen Saver Promotion, Standby Time | general.screenSaverAd, option.screenSaverTimer (3, 10, 20, 30 min) | on, off | Home & look › Screensaver | built — Screen Saver Promotion as LG names it; Standby Time is LumaTV's Screensaver after (`screensaver.afterMin`: 1, 3, 5, 10, 15, 30 min, 1 h, 3 h, Off), which the compositor runs LG's screen-saver timer at; `option.screenSaverTimer` is not written |
| Pointer Options: Tracking Speed, Pointer Size | option.pointerSpeed, option.pointerSize | slow, normal, fast | Remote & pointer | covered |
| Live Plus, Live Promotion | option.livePlus, option.livePromotion | on, off | System › Support › Privacy | built — with the other consent rows; LG writes Live Plus at once, LumaTV asks before it turns on (it is consent); Live Promotion waits for Live Plus, as LG's does |
| Settings Help | option.helpOnSettings | on, off | - | cannot: LG's help box; LumaTV's own help sheet replaces it |
| Touch Lock | general.touchLock | on, off | - | cannot: panel buttons only; the C4 has none |
| Emergency Information | option.emergencyInformationAtsc30, emergencyInformationLanguageAtsc30 | on, off | System › Accessibility › Emergency Information | built — shown only where the TV's config `system.supportATSC3tuner` is true, as LG shows it; the owner's TV has no ATSC 3.0 tuner (read 2026-10-26), so the row is not there |
| Screen Off Time (standby screen) | option.screenOffTime | 5, 10, 30, 60, 120 | - | cannot: Always Ready hardware sensor models; LG hides it on this set |
| Motion Sensor Sensitivity | option.motionSensorSensitivity | low, medium, high | - | cannot: motion-sensor models only |
| View Transition Sound | general.tvOnSound | off, veryLow, low, medium, high, veryHigh | Sound › Advanced (TV Power Sound Volume) | built |
| Artistic Display Timer | option.artisticDisplayTimer | off, 10, 30, 60, 120; hidden now | - | cannot: lifestyle models; LG hides it |
| Adaptive Power Delivery | general.adaptivePowerDelivery (no key on this set) | no description | - | cannot: USB-C power models only |

### System › Signature TV Settings

| LG item | Setting or luna method | TV answers | LumaTV | Status |
|---|---|---|---|---|
| Always-on, Always-on Off Time | general.alwaysOn, alwaysOnDisableStartHour, alwaysOnDisableStartMinute, alwaysOnDisableEndHour, alwaysOnDisableEndMinute | on, off | - | cannot: SIGNATURE models only; the TV answers no such key |
| SIGNATURE Opening, Welcome Feature, Bluetooth Speaker Mode | general.tvOnScreen, welcomeFeature, blueToothSpeakerMode | effect, liveTV | - | cannot: SIGNATURE models only |

### System › Safety

| LG item | Setting or luna method | TV answers | LumaTV | Status |
|---|---|---|---|---|
| Lock control (on or off, needs the PIN) | lock.parentalControl, lock.systemPin; luna com.webos.notification createPincodePrompt | True, False | System › Safety | built — state only: a lock changes only with the PIN, in LG's own screen (the page's last row); the PIN is never read |
| TV Program Locks (TV Lock, Movie Lock, ratings) | lock.tvRatingGeneralAge, tvRatingGeneralDialog, tvRatingGeneralLanguage, tvRatingGeneralSex, tvRatingGeneralViolence, tvRatingChildrenAge, tvRatingChildrenFantasy, movieRating, tvRatingEnglish, tvRatingFrench | off, g, pg, 14, ma | System › Safety | built — state only (On when any rating is set), and Movie Lock's rating |
| Downloadable Rating | lock.downloadableRrt | free text; hidden now | - | cannot: a rating table broadcast by the station; empty on this set |
| Channel Locks | luna app com.webos.app.channeledit target channelLock |  | - | cannot: a lock changes only with the PIN, in LG's own screen; the list is LG's channel editor |
| Application Locks | lock.applockPerApp | True, False | System › Safety | built — state only |
| Input Locks | lock.inputBlock | 0 to 4294967295 | System › Safety | built — state only |
| Reset Password | lock.systemPin, lock.initialPinCode | secret, not read | - | cannot: the PIN is never asked for or changed here; LG's own screen does it |
| Rating locks (Brazil, Saudi, Singapore, Japan, Ziggo, VOO) | lock.ratingBR, ratingSA, parentalGuidanceSg, parentalGuidanceJp, ziggoRaiting, vooRating | off, 10+, 12+, 14+, 16+, 18+ | - | cannot: other countries' systems; LG hides them |

## Support

### Software Update

| LG item | Setting or luna method | TV answers | LumaTV | Status |
|---|---|---|---|---|
| Software Version | luna com.palm.systemservice/osInfo query (core_os_release), com.webos.service.update getVersionChecked |  | System › Support › Update | built — read from the TV |
| Check for Updates | luna com.webos.service.update checkUpdate, getStatus, getContent, getProgress, startUpdate, com.webos.service.pkgUpdate statusAll |  | System › Support › Update | built — the update status is read and shown; the check sends the TV's identity to LG and an install restarts the TV, so the row opens LG's Software Update screen, except while updates are blocked (next row) or the block cannot be read: then it is dimmed, says "Updates blocked", and opens nothing and calls neither `checkUpdate` nor `startUpdate` |
| Block LG system updates (not LG's; LumaTV's) | org.webosbrew.hbchannel.service getConfiguration / setConfiguration `{blockUpdates}` (the Homebrew Channel's flag `/var/luna/preferences/webosbrew_block_updates`), `/etc/hosts` for snu.lge.com, su.lge.com, su-ssl.lge.com, su-dev.lge.com | on, off | System › Support › Update | built — a switch, on; the second line is what the helper's `updateblock` topic says is live (`Active`, `On; active once the TV restarts`, `Off; still blocked until the TV restarts`, `Off; LG's update can reach this TV`). Off asks twice and says "LG's update can remove root and LumaTV.". The channel reads its flag at boot, so a change applies at the next restart. `lumatv status` carries `updateBlock`, `lumatv updateblock status` reads it alone; not run on the set |
| Open apps without updating (not LG's; LumaTV's) | luna com.webos.appUpdateService statusAll (LG's list of installed apps with a newer version, read by SAM); `/mnt/lg/cmn_data/var/palm/data/com.webos.appInstallService/updateInfo` | on, off | System › Support › Update | built — a switch, off at first; the helper keeps LG's list empty while it is on, so an app opens as it is instead of asking "You must update this app to launch it", and puts the list back when it is turned off. The second line is the helper's `openapps` topic (`On; no app is waiting for an update`, `On; clearing LG's list`, `On; clearing once LG's updater is idle`, `Off; LG lists N apps as waiting for an update`). Nothing of the network is blocked: the store updates an app by hand as before. `lumatv status` carries `openApps`, `lumatv openapps status` reads it. docs/research/app-update-block-result.md |
| Auto Update | support.automaticUpdate | on, off | System › Support › Update | built — turning it on needs LG's terms (`eulaStatus.generalTermsAllowed`), so the switch only turns off until they were accepted in LG's screen |
| Revert to the previous software | luna com.webos.service.update revertSWImage |  | - | cannot: expert-mode downgrade LG gates behind its own key sequence; never offered |
| LED Driver information | luna com.webos.service.panelcontroller getCurrentLedFirmwareInfo, updateExternalChipImage |  | - | cannot: factory panel firmware; LG hides it from owners |

Read on the TV 2026-10-28 (`48ee380` installed, LumaTV's compositor; captures in `update-block/`): `grep lge /etc/hosts` maps `snu.lge.com su-dev.lge.com su.lge.com su-ssl.lge.com` to 127.0.0.1 and ::1, so LG's update servers are blocked at the hosts file. `lumatv updateblock status` fails on the installed tool (`line 3755: verb_updateblock: not found`, the definition sat inside `capture_start`; fixed in `dbc3f9b`, not installed). Settings > System > Support > Update shows Software Version `webOS25 / 10.2.1-5202`, Update status "No update running", Auto Update off, "Block LG system updates" with its switch on and dimmed, and the second line "Homebrew Channel: not allowed by the compositor" (the helper's read of the channel's flag is refused under LumaTV's compositor, so the row cannot be changed from there and only the hosts file proves the block); "Check for Updates" dimmed, "Updates blocked", never takes focus, so it is inert.

### User Guide, Help, Diagnosis

| LG item | Setting or luna method | TV answers | LumaTV | Status |
|---|---|---|---|---|
| User Guide | luna app com.webos.app.tvuserguide |  | - | cannot: LG's web guide in its own browser app |
| Quick Help | luna app com.webos.app.self-diagnosis |  | - | cannot: LG's guided troubleshooter |
| Screen Self-diagnosis | luna app com.webos.app.customersupport target pictureTest |  | System › Support › Tools | built — opens LG's Customer Support app at its picture test (the app, not Settings) |
| Sound Self-diagnosis | luna app com.webos.app.customersupport target soundTest |  | System › Support › Tools | built — opens LG's Customer Support app at its sound test; the TV speaker must be the sound out |
| Memory Optimizer | luna com.webos.service.recent removeAllRecents, com.webos.notification createToast |  | System › Support › Tools | built — asks first; clears LG's recent apps (`recent removeAllRecents`); not run on the set |
| Home/Store Mode | option.storeMode (home, store) | home, store | - | cannot: a retail demo mode that locks the TV into a loop; never offered |
| Store Mode Settings | option.storeMode | home, store | - | cannot: retail demo mode |
| IP Control Settings | luna app com.webos.app.installation; ipcontrol powerOnDefaultMinor |  | - | cannot: LG's installer sequence for control systems; the helper's Home Assistant link is the supported path |
| TV Information: Device Name | network.deviceName |  | System › Support | covered — shown; renaming needs the on-screen keyboard (build) |
| TV Information: Model, Model Code, Serial Number | luna com.palm.systemservice/deviceInfo query (product_id, serial_number) |  | System › Support › TV info | built — read only |
| TV Information: webOS TV Version | luna com.palm.systemservice/osInfo query (core_os_release, core_os_release_codename) |  | System › Support › TV info | built — read only, as LG's `webOS<major+15> / <version>` |
| TV Information: Total Power On Time | luna com.webos.service.panelcontroller getPanelUsageTime |  | System › OLED care | covered |
| TV Information: Available Internal Storage | luna com.webos.service.attachedstoragemanager getProperties (INTERNAL_STORAGE) |  | System › Support › TV info | built — read only |
| TV Information: MAC Address (Wired, Wireless) | luna com.webos.service.connectionmanager getinfo |  | System › Support › TV info | built — read only |
| TV Information: ESN, VSN, Widevine, Dolby Vision, Patent Information | luna com.webos.service.sm/crypto checkSeStore, com.webos.service.pqcontroller getInfo (dolbySWVersion), sm/deviceid |  | System › Support › TV info | built — read only; the VSN is hidden by the TV on this set, Patent Information (a web address) is left out |

### Privacy & Terms

| LG item | Setting or luna method | TV answers | LumaTV | Status |
|---|---|---|---|---|
| User Agreements | luna app com.webos.app.firstuse-overlay target eula |  | - | cannot: legal text LG shows in its own sign-off flow; accepting is a person's act |
| Legal Notice, Open Source Licenses, Content Display Policy | LG's web pages and an in-app licence list |  | - | cannot: long legal documents opened in LG's reader |
| Do Not Sell My Personal Information | general.doNotSellMyPersonalInformation; luna com.webos.service.admanager updateDNS | on, off | System › Support › Privacy | built — asks first; tells LG's ad service (`admanager updateDNS`), and the setting follows |
| Advertisement: AD ID, Reset AD ID, Limit AD Tracking | luna com.webos.service.admanager resetIFA, com.webos.service.sm/deviceid getIDs, general.lmt, general.adCookie | on, off | System › Support › Privacy | built — the AD ID shown, Reset AD ID (asks first, `admanager resetIFA`), Limit AD Tracking a switch |
| App Permissions: Camera, Microphone, Nearby Devices, File Access | luna com.webos.service.ppm queryPermissions, setPermission {appId, privacyGroup, status}; option.cameraResourcePermission, option.nearbyDevicePermission | allow, deny | System › Support › Privacy › App Permissions | built — LG's four lists, a switch for each app; the camera's and the nearby devices' tables are TV settings written whole with one flag changed, the microphone's and the files' go through `ppm`; turning one on asks first; not run on the set |
| Delete My Personal Information: Delete Viewing Information, Delete Voice Information | luna com.webos.service.sm/deviceid getIDs {idType: LGUDID}, usercontextmanager reset {toast, bodyData: {isDeleteAccountAllData, lgudid}}, userintentmanager reset {target: viewingInfo or voiceInfo, toast}, lg.thinqai.adapter deletePrivacyData |  | System › Support › Privacy › Delete My Personal Information | built — each asks first (danger style) and waits for LG's terms (`eulaStatus`: generalTermsAllowed, voiceAllowed) and the network (`connectionmanager getStatus`: isInternetConnectionAvailable), as LG's; the buttons then say Done; not run on the set |
| Delete My Personal Information: Delete Voice ID | luna lg.thinqai.adapter/vid isVoiceIdRegistered, deleteVoiceId {accountId} |  | - | cannot: the signed-in user's number (LG's `activeUser`) is the parameter and LumaTV has no LG account; it stays in LG's screen |
| CMP Settings (consent) | general.nativeConsentAd; luna com.webos.service.admanager launchCMPApp | hidden now | - | cannot: LG's consent screens in the cmp-client app |
| User Report | option.faultLogUpload | True, False; hidden now | - | cannot: the TV hides it on this set (visible: false) |
| LG Support Center | LG web link |  | - | cannot: opens LG's support site in a browser |

### Reset

| LG item | Setting or luna method | TV answers | LumaTV | Status |
|---|---|---|---|---|
| Reset to Initial Settings: Reset All, Reset all except network settings | luna com.webos.service.devicereset doReset; luna com.webos.notification createPincodePrompt |  | System › Support › Reset | built — asks, then LG's own PIN prompt (`createPincodePrompt`, the page never sees the digits), then asks again; `devicereset doReset {resetType: user or userKeepNetwork}`; not run on the set |

### Hidden or retail-only

| LG item | Setting or luna method | TV answers | LumaTV | Status |
|---|---|---|---|---|
| Commercial and hotel mode (80 keys) | commercial.*, hotelMode.* |  | - | cannot: hotel and signage installs; the TV hides them |

## Other LG menus

### Network (LG opens its Network sub-app from General › Network: com.webos.app.firstuse-overlay target network)

| LG item | Setting or luna method | TV answers | LumaTV | Status |
|---|---|---|---|---|
| Wi-Fi Connection: list of networks, Join (password, hidden network, WPS) | luna com.webos.service.wifi findnetworks, connect, getprofile, getprofilelist, deleteprofile |  | Network › Wi-Fi › Join Network | built — the list, a password on the keyboard, a hidden network; WPS and the saved-network list are not offered. Method names are webOS's, not run on the set |
| Wired Connection: connect, status | luna com.webos.service.connectionmanager getStatus, getinfo |  | Network › Wired | covered — read only; the cable has nothing to set |
| IP settings: Automatic or Manual (IP address, Subnet Mask, Gateway, DNS servers) | luna com.webos.service.connectionmanager setipv4, setdns |  | Network › Wi-Fi, Wired › IP Settings | built — method names are webOS's, not run on the set |
| Proxy | luna com.webos.service.connectionmanager |  | - | cannot: LG's menu has no proxy screen on this webOS; nothing to mirror |
| IPv6 | network.ipv6Enable | true, false | Network › Details | built |
| TV Name (Device Name) | network.deviceName |  | Network › Details | built — edited with the on-screen keyboard |
| Wake from the network (TV On With Mobile via Wi-Fi) | network.wolwowlOnOff | true, false | Network › Wi-Fi | covered |
| Bluetooth advertising (TV On With Mobile via Bluetooth) | network.bleAdvertisingOnOff | on, off | Network › Details | built |
| Allow mobile device access | network.allowMobileDeviceAccess | True, False | - | cannot: LG's Settings has no row for it (its bundle never reads or writes the key); the phone-connection flow that uses it is LG's connection wizard |
| Screen Share, AirPlay and HomeKit, Device Connection Settings | luna app com.webos.app.connectionwizard; AirPlay and Miracast services |  | - | cannot: LG's pairing and phone-mirroring set-up, which needs the phone's side |
| LG Connect Apps, TV On with Mobile pairing | luna com.webos.service.iotclient |  | - | cannot: LG ThinQ cloud pairing |

### LG Account and family

| LG item | Setting or luna method | TV answers | LumaTV | Status |
|---|---|---|---|---|
| LG Account: sign in, sign out, manage | luna com.webos.service.accountmanager getLoginID, getLoginUserData |  | - | cannot: an account sign-in is typed and confirmed by a person in LG's own flow; never exposed to AI access |
| Family Settings | luna app com.webos.app.familycare |  | - | cannot: LG account family service |

### Quick Settings (LG's own quick menu, QuickSettings QML on the TV)

| LG item | Setting or luna method | TV answers | LumaTV | Status |
|---|---|---|---|---|
| Picture Mode | picture.pictureMode | personalized, vivid, normal, eco, cinema, sports, game, filmMaker, expert1, expert2 | Quick panel (ShellHost) and Picture › Mode | covered |
| Sound Mode | sound.soundMode | aiSoundPlus, aiSound, standard, movie, news, sports, music, game | Quick panel and Sound › Mode | covered |
| Sound Out | sound.soundOutput | tv_speaker, tv_speakerbar, external_optical, external_arc, bt_soundbar, wisa_speaker, mobile_phone, lineout, builtin_soundbar, headphone, bt_audio, tv_external_speaker, tv_speaker_headphone, tv_speaker_bluetooth (+6) | Quick panel and Sound › Output | covered |
| Adjust Contrast, Adjust Sharpness, Color Depth, Tint, Black Level (Video Range), Color Temperature | picture.contrast, sharpness, color, tint, blackLevel, colorTemperature | 0 to 100 | Picture tabs | covered — the quick panel stays short; the same rows are one step away on the Picture tabs |
| Brightness (OLED Pixel Brightness) and Battery Brightness | picture.backlight | 0 to 100 | Picture › Mode | covered |
| Energy Saving | picture.energySaving | auto, off, min, med, max | Picture › Mode | covered |
| Eye Care (Reduce Blue Light) | picture.eyeComfortMode | on, off | Picture › Brightness | covered |
| Care Picture Settings, OLED Panel Care | other.oledCareMode | off, comfortCare, cinemaCare, kidsCare | System › OLED care | covered — System › OLED care |
| Screen Off | option.screenOff |  | System › Time & power | built |
| Timer (Sleep Timer) | tvReservationAgent timer/sleep |  | Quick panel and System › Time & power | covered |
| Limit Setting, Volume Limit | hotelMode.maximumVolume, hotelMode.minimumVolume |  | - | cannot: hotel mode only; LG hides it |
| Game Optimizer | com.webos.app.gameoptimizer |  | Inputs › Devices | cannot: LG's own app, see above; the Inputs row opens it |
| Multi View | luna com.webos.service.multiviewcontroller |  | - | cannot: LG's side-by-side player (not on this set's inputs) |
| Music Search (hum to search) | luna lg.thinqai.adapter |  | - | cannot: LG ThinQ cloud service |
| Network | connectionmanager |  | Quick panel (Wi-Fi tile) and Network | covered |
| Privacy & Terms, External Devices | the Settings rows above |  | System › Support, Inputs › Devices | built — Support › Privacy; External Devices on Inputs & devices |
| Touch Lock | general.touchLock | on, off | - | cannot: panel buttons only; the C4 has none |
| Picture Plus, Sound Plus, Daily Reminder, Remote Pointer (Simple Mode tiles) | option.pqPlus, option.soundPlus, general.lifeAlarm, general.remotePointer | True, False; hidden now | Remote & pointer (pointer) | covered — the others only exist in Simple Mode, which is not offered |

### LG apps Settings opens

| LG item | Setting or luna method | TV answers | LumaTV | Status |
|---|---|---|---|---|
| Picture Wizard, Sound Wizard, One Touch Sound Tuning, Bluetooth Surround Tuning | com.webos.app.picturewizard, soundwizard, onetouchsoundtuning, btsurroundautotuning |  | - | cannot: listening and viewing tests in LG's own apps |
| Channel Edit, Channel Setting | com.webos.app.channeledit, com.webos.app.channelsetting |  | Inputs › Channels | cannot: LG's own apps, see Channels; the Channels page's last row opens LG's channel screen |
| Software Update app, Self-diagnosis, Customer Support, User Guide, Remote Control Guide | com.webos.app.softwareupdate, self-diagnosis, customersupport, tvuserguide, remotecontrolguide |  | System › Support | built — the update's state, the self-diagnosis and the information; the guides stay LG's |
| Accessibility app, Accessibility overlay | com.webos.app.accessibility, com.webos.app.accessibility-overlay |  | System › Accessibility | built — the Accessibility page |
| Gallery of LG apps (Discovery, Browser, Weather Location, Installation, First Use) | com.webos.app.discovery, browser, weatherlocation, installation, firstuse-overlay |  | - | cannot: store, browser and installer flows |

## Layout audit 2026-10-27

Full Settings audit (98 scenes, dark and light, 100 % and 200 % text) went from 17 failing scenes to 0.

| Before | Cause | Fix |
|---|---|---|
| AI access, light: captions and times at 2.1-2.6:1; Allowed/Denied at 1.6-2.4:1 | ink3 captions; status colours used as text | captions in ink2; `Lu.positiveInk`/`warningInk` beside `dangerInk`, `dangerInk` darker on light |
| AI access 200 %: Pair a new assistant over Lock out all AI | Lock row pinned to the page bottom | pinned only while the activity list leaves room |
| Segmented controls, dark: Clock 3.5, Panes/Arc 4.1, Advanced 4.4, LAN only 4.0 | light wash and tray over a bright wallpaper lifted the background toward the label | tray and chosen/focused plate shade away from the label (a tint on light); dark `focusWash` 0.07 -> 0.05 |
| Segmented controls, light: Normal/Flat/Deep 4.1-4.4 | same, darkening | white plate on light |
| Standard (Sound), Stand/Wall-mounted, Auto/Off, Not installed: 1.6-2.9 | disabled opacity 0.55, doubled when a disabled row holds a control | opacity 0.76; controls in a disabled row do not dim twice; row value in ink |
| Home Assistant (refused, off) 200 %: title over status chip | chip beside the title | chip drops under the title when it does not fit |
| Join Network keyboard: Back cancels 2.3-2.8, Done saves 1.8 | ink3/ink2 on the pane | ink |
| Support reset, light: Reset All 4.2 | dangerInk too pale | darker |
