# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

An app left paused on a video no longer keeps the TV bright: LumaTV asks the media server (`com.webos.media/getForegroundAppInfo`, the list LG's own screen manager reads) whether the foreground app's pipeline plays, and a paused, loaded or ended one is a still picture. The panel dims after the usual wait, the screensaver covers it at the next idle question, and a key ends the saver with the app still paused. A video that plays still holds both off for as long as it plays. An app the media server does not list (an HDMI input) is treated as before. The standby countdown under the saver (`standbyHours`) no longer counts such a paused app as sound, so the TV powers off after the hour as it does for any idle screen; an app that plays still holds it off. This works for any app on the media server (Marquee, YouTube, Netflix, Plex) and needs nothing from the app.

Quick Settings has one OLED pixel brightness box with its own slider and an Auto pill, replacing the separate Auto brightness tile (saved arrangements show the brightness box where the old tile was). While Auto follows the room the slider follows the helper's level and a small bulb shows the room's light as a percentage of the helper's dark-to-lit scale. The pointer presses or drags the slider and presses Auto; the D-pad moves between the slider and Auto with Up and Down.

UniFi no longer reports "multiple devices are using the same IP address" for the TV after a restart: the boot step limits ARP answers to the interface that owns each address before the network comes up, instead of when the helper's guard starts. LAN traffic now leaves through the wired interface with its address: while Wi-Fi shares the subnet, its connected route is kept 100 metric steps behind the wire's.

After a restart the TV no longer opens the last HDMI input and wakes the device behind it while LumaTV loads: Home is the first thing on screen, unless an input was what was on screen before the restart.

Home is edited in place: holding OK on a widget starts editing (the widgets wiggle and a toast says so), with no bar over Home. OK on a widget, the dock or the status bar opens its own menu with Move, Resize, Remove and its options; arrows resize on the side pressed and the pointer drags corners; neighbours are pushed aside and glide; every change is kept at once, "Undo changes" puts Home back, and Back or three idle minutes leave. A "+" in the first free space adds widgets or a new dashboard; dashboards are switched, renamed and removed from the profile button.

Settings has nine sections grouped by what a person wants to do (Picture, Sound, Inputs & channels, Network & devices, Remote & pointer, Home & look, People & access, Plugins, System), with plainer names, a rail that never scrolls, and no hand-offs to LG's Settings app. LumaTV runs its own channel scan, single-channel tuning with a live signal meter and a Channel Manager. Locks for apps and inputs use the owner's profile PIN on every LumaTV launch path. Panel protections are shown as their real state. AirPlay shows its state, with one row opening LG's AirPlay & HomeKit screen. Home's cards fade away while Settings is open, leaving the wallpaper behind its glass.

The clock card has seven faces for any size, and OK on it opens Alarms, Timers and a Stopwatch; an alarm rings while the TV is on, even when muted, rising over 30 seconds, and a running timer shows a small dim pill that moves each time it appears and never covers full-screen video. A calendar card (month, agenda or week) and a full calendar (day, week, month) show the calendars Home Assistant shares with the TV. The Smart home room row can be reordered, renamed and hidden per profile (All included), with a "+" to bring rooms back. The glass slider uses rounded rectangles that match the cards.

Smart home is the one Home widget for the house: a glass room row (All, then each room) above cards that scroll and fade under it; in All each card names its room. Cards put the icon at the side, fit long names by wrapping before shrinking, and show more when made wide or large (a brightness bar, colour swatches, a speed row, a thermostat's target, a sensor's trend or chart, a camera's picture), which the pointer can work directly. Each profile pins, orders, hides and sizes its own cards; the rest are sorted by what changed and what is used at that time of day. Holding OK on a card, or the Menu key, opens one pop-up per kind with Pin, Move (pinned cards, in all four directions) and Hide; long pop-ups scroll. The At home and Cameras widgets are retired: an existing one becomes a Smart home card in the same place. CH+ and CH− switch rooms.

Settings tabs, choice rows and menu choices are a glass slider: a raised glass pill moving in a recessed tray, with no underline.

Moving a dock tile glides: the other tiles slide aside, a second press redirects them, Back glides everything home, and the pointer can drag the lifted tile. Holding a dock tile opens a sheet (Open, Move, Hide, Rename, Uninstall for the owner). App names under focused dock tiles are a per-profile setting, off by default. A scrolled dock fades its top row instead of cutting it, and the profile pill's focus is as bright as the round buttons'.

Picture tiles show focus as a zoom alone: dock and library icons and camera tiles lose their glow and lit plate, and a focused dock tile's name is a pill across its own tile, so it never covers a neighbour. Cards without a picture keep the lit glass, which the status bar's buttons and profile pill now share. Up and Down between Home's cards and the status bar go to the control over or under the card by its place on screen, in any arrangement of the bar. The All Apps tile can be moved like any other tile. The dashboard editor's selection ring matches its card from the first frame.

Smart home cards show their room beside the icon, drop it from names that start with it, and wrap long names to two lines.

The screensaver's block drifts continuously, about 30 seconds to cross its own width, and bounces where the clock's ring or the words touch the screen's edges, instead of stepping and fading to a new spot; its brightness cap and slow dim are unchanged. While the screen saver is up, holding Up or Down on the remote speeds up or slows its glide until the saver ends.

Inputs & devices keeps the receiver's devices through refreshes and lists them under their HDMI port with their own icons. Every Settings row has a fitting icon. Prime Video ads shows Blocked, Needs an update (with the Prime Video version) or Off from the filter's real result. The Dynamic tint switch is gone with the glow it drove.

Every profile can set its own theme, colours, glass, wallpaper, text size, screensaver style and clock, and keeps its own dock; a new profile starts from the owner's look. Picture, sound, network, plugins and panel-care timing stay with the owner, and the helper refuses those writes from other profiles.

Home and video apps take their picture mode the moment they come to the front, while the app transition still covers the screen, instead of 0.2 s (Home) and 1 s (video apps) later; the veil over an arriving video card is held until the mode shows, and Home dims after its return when the mode is still being switched (400 ms at most); quick switches, a cancelled launch and a failed call end in the mode of the app in front. The helper's log collapses repeated identical kernel lines into one line with a count.

The Home dock sizes its icons to the card. A resized dock grows its tiles (and their padding and gaps in proportion) up to 1.5 times the layout's `tile`, in the balanced rows that show every app largest; the dock layout's `tile` stays the minimum and `tileMax` caps it (`tileMax` equal to `tile` keeps the fixed size). A card that cannot show every app at the minimum keeps its columns and scrolls by whole rows.

Home arrow navigation skips closed profile controls. Entering the app dock from the side selects a visible icon on the entry edge instead of jumping to the last-used icon.

In the dashboard editor, the directional buttons can carry a widget over occupied cells. Occupied positions show the invalid preview and cannot be placed; an open position can still be reached.

Moving the cursor off the chosen chip of a Settings chip row (Ambient light > Mode, any segmented row) springs the cursor plate from that chip to its neighbour; it no longer flies in from the row's top-left corner.

Prime Video ad filtering handles guarded checks for live pre-rolls being enabled or disabled, regardless of their order or number. An unrecognised use still leaves the player unchanged.

Profiles can keep and switch between named, private Home dashboards. A new profile starts its dashboard guide on an empty canvas with the apps dock; replaying the guide creates a new draft and leaves saved dashboards alone. The D-pad keeps working when the dashboard library loads or recovers after a failed read.

The Live TV Tuner requires requester confirmation before replacing network viewers on another frequency. Legacy players receive HDHomeRun error 805 without interrupting playback; stations on the same frequency still share.

The game recorder's receiver is part of the LumaTV server now: the address starts as `http://192.168.1.69:8795`, and a saved `http://192.168.1.69:8765` reads as it. The Python receiver (`game/replay-receiver/`) and its image workflow are removed.

The selected chip's accent underline on segmented chip rows keeps its gap below the label at every text size: the chip grows with the label's line height instead of the mark overlapping it at 200% text.

The cursor on a segmented chip row (Settings) is a brighter plate of the theme's ink that lifts with the focus scale and a small rise, with no outline ring; the chosen chip keeps its accent fill and underline, and lifts when the cursor is on it.

The quick panel's receiver row and the receiver page's sound mode heading name the format the receiver plays in words (`Dolby Atmos · TrueHD`, `Dolby Digital Plus · Dolby Surround`, `DTS-HD Master Audio`, `Stereo`) instead of its raw telnet text (`DOLBY AUDIO-DSUR`); a mode the table does not know is shown as sent.

The weather settings show "Forecast data: Open-Meteo" as a caption under the ZIP code while the built-in source is in use, as Open-Meteo's terms ask; it is absent when a Home Assistant entity supplies the weather.

Frames 2 and 3 of a whole-screen change (the library opening, Home's return) copy the page drawn last instead of drawing the whole screen again when the copy covers 75 % or more of the panel (`BURST_COPY_PERCENT`): the same pixels, and the host compares every frame with the frame drawn whole. The library's open draws 7 layers in those frames instead of 84.

Home's return from the library no longer draws the whole screen three times. While a sheet covers Home the floor keeps Home as the frame before it, and the frames that owe the sheet's place copy the floor and draw the layers that changed (40/34/34 layers where there were 84/85/85), with what the floor was behind by when the sheet came added to what Home changed meanwhile. No render target is added: the floor is the one Home already had. The host compares every frame with the frame drawn whole: 0 differ. On the set the apps-grid gate at 120 Hz dropped 0 frames in six runs (18 cycles).

The screensaver shows the weather again. The helper's events carry the stored reading without the `state` word its snapshot has, so after the first refresh the saver took every reading for stale and drew only the date; it now judges a reading by its own `fetchedAt` and `staleAt`. The row is part of the dimming, drifting block: temperature at the cap's full ink, the sky in 78 % of it.

A new render target is cleared by one GPU clear when it is made, where zeros were uploaded in 256 KiB bands (33 GL calls a target): no zeros are held on the CPU and the calls are the same at any size. The frame ring's `D` line names the render targets a frame made, and `perf/ringsum.py` sums them for the gate's windows.

LumaGame's Steam page has a second way to link, "Use a Web API key": a 32-character key made at steamcommunity.com/dev/apikey and the account's SteamID (or profile address or name), typed on the TV's hex and letter keys. It creates no sign-in session, so nothing renews or expires (a password change should not end it; unconfirmed until the first real link); it is read-only (library, play time, achievements) and has no friends or favourites. The key is kept in the engine's private `apikey.json` (0600), sent only as `key=` to Steam, never logged, and removed by Sign out; a refused key shows "Steam did not accept the key" and is not tried again, and the engine never opens a QR sign-in by itself. Protocol: `auth-key` request, `api-key` method, `bad-key` failure (additive, protocol stays 1). What Valve documents and what is still to be confirmed is in `docs/research/steam-web-api-key.md`. Built, not installed.

Block Prime Video ads works again on Prime's player of 23 November 2026, whose media-events method no longer begins with the call the blocker looked for, so the blocker left the whole player as it was and the ads showed. Each report change is now found by its method name alone and only the ad changes must apply; a player they do not fit is still served unchanged, and now the helper's log says why and Settings shows "Ads may show: Prime Video changed its player" instead of counting the blocker as on. The new-stack pause ads, live pre-rolls and the ad beacon client are blocked too, as in AmazOff's build-patch.js.

Home keeps 7.9 MiB less in the UI's heap (host, 23.25 to 15.34 MiB tracked at Home idle): with the default wallpaper grade the picture lives only in the wallpaper layer, and a copy is made while a palette, saturation or contrast is on. The render engine no longer allocates a full-size zeroed buffer for each render target or for the warm-up picture (largest transient 8.3 MiB to 0.25 MiB, host), which the compositor's no-trim heap would have kept resident. A host heap audit (`--features heap-audit`, `tests/heap_audit.py`, `host_budget.py --surfaces heap`) and its findings are in `docs/research/memory-map.md`. Built, not installed; on-set numbers are pending.

The game recorder makes its own cut points: it asks the game for a keyframe when Record starts (the file starts there, and a calm failure follows if none comes in three tries over 15 s) and every 5 s (or 10 s, or only when Save clip is pressed) while the TV's memory or long replay is on, never with the recorder off or while the picture is recovering; a stream that has sent one keyframe for the whole session can now be cut. The ring and the NAS buffer keep whole GOPs and never drop the newest keyframe, the Recorder drawer says "Waiting for a keyframe" until one is held, and one Game recorder page in Settings › Picture and stream replaces each integration's section, with the NAS address `http://192.168.1.69:8765` filled in. The extra keyframes cost roughly 0.5 % of the bitrate at 5 s (estimated from a 4K120 HEVC clip); not yet confirmed on a moving game.

LumaGame gives its memory back while another app is in front. On hide, with no stream, it lets go of its layers, decoded art, backdrops held ahead and the renderer's caches and trims the heap (the task manager keeps its card from a 640 x 360 copy); the page and its art come back on return. After 10 minutes hidden with no session, recording, TV-game launch, pad lease or sign-in under way it closes by its normal close path, and the next open is a cold start.

The helper's standing `luna-send` subscriptions (13 child processes, 5.2 MB) are held by one 32-bit bus client, `lumatv-lsbridge` (0.4 MB), which the helper carries, stages with its hub role and keeps running. A bridge that cannot start, register or stay up leaves each subscription on a `luna-send` of its own. The on-demand Bluetooth scan keeps its own `luna-send`. Checked on the TV (2026-11-24): the first reply of all 13 equals `luna-send`'s, and after the bridge is killed the helper starts another within 0.1 s and every subscription is back within 30 s.

Going back from a game page to Home puts Home's art up on the first frame without copying and uploading its 8 MB again: its layer is held hidden, one at most, while the Library and the page are open. The frame gate times a close that acts on the key's release from the release, as it does an open.

A page or tab chosen while Settings is open is, at 120 Hz, made in the dark beside the page on screen, 24 layers a draw, and shown on one frame six refreshes after its last layer, so the frame that shows it makes and uploads nothing. Made and drawn in one frame, the 69-72 layer pages of the `settings-scroll` walk took 9.1-9.9 ms of GPU against 8.3 ms. A rail step within 200 ms of the last gives up the page being made, and the page the rail rests on is made 120 ms later. Below 100 Hz, or with under 160 layers or 64 groups left in the scene, a page is made where the other stands, as before.

The tuner tells clients which stream is smooth. `/status.json` gives every converter profile an `interlacedFps` (30 for all six: a 1080i or 480i station comes out at 29.97 whole frames; `null` for a profile that would keep the field rate), and `/lineup.json` gives a channel `interlaced`, `height` and `fps` once its MPEG-2 picture has been seen on air, kept across restarts and left out before that. A client that prefers smooth motion takes the original stream for interlaced channels and a profile whose `interlacedFps` is null or 50 and up otherwise.

The tuner's converter gives way to an app only when the hardware it needs is really taken. It stopped for every app other than Home and LumaTV; now it keeps running beside a native game (LumaGame, Punktfunk) whose own stream is up, as long as the media server's pipelines leave it one video decoder, one MPEG-2 core and the encoder. A pipeline that holds the last of them closes it whoever it belongs to, and the page names the holder (`netflix holds the video decoders (4 of 4)`). Not yet measured on the set.

The Steam engine keeps its latest access token in `token.json` (0600) and reuses it until a minute before it ends, so a normal day renews once instead of at every start; a refused renewal logs Steam's error number. The saved library is served for an hour instead of five minutes, the profile picture is looked up only when the library is or none is kept, and game-page community data is kept in memory for an hour instead of ten minutes. A start with a fresh library now asks Steam for nothing.

The trace ring (`ctl ring`) gets one `L` line per drawn frame: the front app and whether the frame shows its saved picture (`snap`), its themed card (`card`), the picture dissolving over the live window (`fade`), the live window alone (`live`) or nothing (`none`), with the window's item and video-hole counts and the open motion's opacity. A reopen's first frames can be read back with `ctl note MARK` and `ctl ring 1500` instead of captures.

LumaGame no longer says the Steam sign-in has expired when Steam only refuses to renew access for a moment, or refuses one game's achievements. A refused renewal keeps the saved sign-in and the account as linked, is not repeated for 30 minutes, and is tried again at the next start; only a week of refusals with no success retires the sign-in. A game Steam refuses with a fresh access token shows no achievements and no warning, and an older access token that is refused is renewed once and the read tried again.

Reopening an app from Home shows its saved picture on the first frame of the open motion and dissolves into the live window over 140 ms once the window's first fresh frame is on screen, so no frame is black. Pictures are 960×540 and at most eight are kept (16.6 MB), freed when the app closes or the picture is evicted. An app whose video fills the screen, or whose window is only video (hardware or protected playback), is saved as a card in the active theme: its initial on an icon tile with its name over the panel colour. An app with a smaller video window keeps its interface with the video's place left transparent.

`?transcode=heavy` makes progressive H.264 at the station's own size and rate: 1920x1080 at 29.97 from 1080i, 1280x720 at 59.94 from 720p60, and an SD or anamorphic station at its own size with its pixel aspect ratio written into the stream (the encoder's own SPS already carries a VUI, so the ratio is inserted into it: 32:27 for 720x480 in 16:9, 40:33 for 704x480 in 4:3). `GET /status.json` gains `transcode`: whether the converter is on and the profiles it makes, best picture first (`heavy`, `mobile`, both measured on the set), for the phone apps to choose from. The docs no longer say `heavy` keeps interlacing, or that key frames come once a second (every 2 s).

Keep apps ready no longer cycles an app the set cannot hold: an app that vanishes without the policy closing it is left alone 15 s, doubled each time (at most 10 min), and comes back only with the extra room of an evicted app. It also skips an app whose CMA cost (measured at launch) would leave under 70 MB of CMA free, and a converter stream asks it to close kept apps, last in the list first, until 40 MB (1080) or 32 MB of CMA is free, holding them closed for the stream.

Passthrough audio starts about a second after a title does, down from about 7 s: the helper connects the decoder at the first Pass-Through instead of 3 s later, and unmutes it with a pair 0.5 s apart only when the kernel reads it muted. The route's `bypassing` phase is gone.

GeForce NOW sessions no longer end for inactivity while the viewer uses the remote. Any remote, keyboard or overlay pad press over a GeForce NOW stream now sends the service one input (the streamer's anti-AFK tap), at most one a second while the "Still playing?" countdown runs and one every 30 s otherwise, where it was sent only during the countdown, which the service was not seen to send before a 600 s idle end. A session the service ended for inactivity returns to the game's page with Relaunch focused in place of Play. Not yet checked on a live session.

Multi Link finds the Plex server's current address itself (the one an app has open to port 32400, else the last one seen, else plex.tv's) and, while Wi-Fi is usable, keeps a host route for it through the router on `wlan0`, following the server when it moves and removing the route when Wi-Fi drops or the plugin is switched off. Before, it was a hand-set route that did not survive a reboot.

LumaGame decodes the game-page backdrops of the games on screen ahead of time (the four nearest focus on Home and in the Library, 33 MB at most, on a low-priority thread), so a game page opens with its art up on the first frame even when OK follows a move at once. A page whose art is not ready opens with its full animation and the art eases in.

LumaGame can keep clips and recordings of a streamed game (GeForce NOW, Punktfunk) as MP4 on BeastNAS, in `Stash/Game Recordings/<game>/`: Settings › Game recorder (off by default) takes the receiver address and the defaults, and the in-stream menu gets a Recorder drawer with Save clip, Record and a Long replay switch. With long replay off, Save clip sends the last seconds (15 by default) from a 128 MB RAM ring on the TV. With it on, the encoded stream goes to the receiver as it arrives, which keeps a rolling buffer capped at 6 GB and cuts the last 1, 5, 15 or 30 minutes (5 by default) from it; a reach the stream's bitrate does not fit in the cap is shortened and said so. Record writes the stream straight to the share from the next keyframe until it is stopped, the stream ends, the set length (2 h by default) is reached or the share runs low. Nothing is re-encoded or written on the TV, decode never waits for the recorder, and when the NAS falls behind or goes away the feed stops with one notice and Save clip goes back to the TV's ring. A recording shows a small mark for 4 s of each minute. The receiver is `game/replay-receiver`.

Settings › Inputs & devices › Devices › Game Optimizer is a native page in place of the link to LG's app, with Game, Picture, Sound and Dashboard tabs and an HDMI input choice at the top of each. It covers Game Optimizer per input, genre, Prevent Input Delay, VRR, AMD FreeSync, ALLM, QFT and 144 Hz Mode; OLED Motion, Dynamic Tone Mapping, Dark Room Mode, Reduce Blue Light, aspect ratio and position, and the genre's stabilizers and picture adjusters with Reset; AI Game Sound and the ten-band Game Equalizer; the Game Dashboard's four tiles and menu colour. Each key is read and written with the dimension LG's own app uses, so any input can be set from the page, not only the one in front; the per-genre keys follow the live signal and are offered only while the chosen input is in front. LG's keep-or-revert prompt for 144 Hz Mode is not reproduced.

The compositor holds the window of an app SAM started as a hidden preload (its command line carries `"reason":"preload"`): the window is mapped and answered as it asks, but never raised, focused, listed or shown until SAM launches the app, when the kept frame is shown at once. Marquee and Apple TV, which ask for fullscreen as they start whatever the preload mode says, therefore no longer come to the front when preloaded. Home and LumaTV's own apps are exempt, and nothing is held while the compositor has no subscription to SAM's life events.

The weather card's day view shows hours for every one of the seven days. With Home Assistant as the source (36 hours from the entity), the helper takes the hours after its last one from Open-Meteo for the same place; today's view starts at the current hour and lists every hour once fewer than a grid's worth are left, so a late evening is no longer empty.

Settings pages of the helper's plugins (Multi Link and the rest) keep their rows when a later read of the plugin fails or the plugin registers its page again; before, one failed read replaced every row with "details appear once the plugin is running" until the next answer.

A layer's clip can have rounded corners that animate with it (`Request::ClipRadius`, after the `Set` or `Animate` it belongs to), so the Home banner-to-cover morph keeps its corners round all the way. The corners are cut in the fragment shader of the clip's feather twin; a layer with square corners draws as before. The compositor reports the request in the last field of `Welcome` (`clip_radius`) and the LumaGame client sends it only then, so a LumaGame built with it runs on a compositor without it, with square corners during the morph.

The panel is kept at 120 Hz whatever is in front. A video can leave the display engine off the rate Home runs at (95.5 Hz after a Dolby Vision 24p film, 100 Hz after a 25 fps video, 144 Hz after a 72 fps one): the TV picks a rate only on a source's first frame, and with no source it changes nothing. While nothing has the main window the compositor reads the OSD interrupt rate (`osd_irq` in `/proc/interrupts`) and, when it is outside 115 to 125 Hz, plays the 30 fps retime clip until the rate reads back: ES pipe (always presented at `vFreq 600`, no picture-mode change), a whole-output window under the opaque UI with no hole, opened for the app in front (300 ms after the source clears at Home, 1.5 s under an app so the app's own next video finds the window free). The clip ends 0.5 s after the rate reads back, or the instant anything takes the main window or the refresh is set by hand. A panel found at its rate is never switched; one `retime:` journal line per switch; a look at rest once a minute. On by default; `--no-retime` and `ctl retime [status|on|off|now [SECONDS]|stop|show|hide]` for hand control.

The Home and Library top bar's profile pill is 1.4 times the nav pill's height wide and carries no "Menu" label: the Steam picture fills it, cover-cropped, or a person sits centred when signed out; it still opens the quick menu.

Dolby TrueHD & Atmos passthrough un-mixes LG's eARC words only once the player says its sink has turned `pcm-multi-ch` back on (`POST /v1/audio-passthrough/flowing`), or 1 s after the arm without that word: LG re-applies its words as that property is written, which ended sessions at the second buffer. LG putting its words back once is undone while only the granted decoder is in use; a second time, or any other input in use, ends the session.

Dolby TrueHD & Atmos passthrough arms while LG plays the player's own stream through its mixer input (`AMIXER4` on the C4 at the Load), once LG's records prove that input carries the arming player's stream and nothing else plays sound: the kernel and audiooutputd list that input alone, SAM names the player's process, and uMS has the player's pipeline holding its PCM mix channel. The session disconnects that input as LG's own stop does and connects the decoder straight after the un-mix, since the output codec follows the main audio input and that input stays LG's mixer input after its disconnect. It takes the input over again when LG connects it anew (three times within 10 s ends the session) and gives it back on every restore while the stream still plays; the journal keeps it for a restart. Anything else connected is refused as before. Not yet tried on the TV.

LumaTV Home's weather card shows the week as a list by default: a glyph, the rain chance and a low-to-high bar for each of up to seven days under the reading. OK on the card enters it on today, Up and Down walk the days, OK opens the day under the focus into its hours (every 3 hours, from 168 hours of forecast, each with a glyph, the temperature, the rain chance and the wind) which grow out of its row on the compositor's spring (a fade in reduced motion), Left and Right switch days, and OK or Back folds the day shut; Back again leaves the card and it is the week once more. The full-screen weather view is reached from the reading: Up from today, then OK. The focus is raised glass, not an outline. The week holds 2 layers at rest, 3 with the focus and 2 with a day open. The helper asks Open-Meteo for 168 hours of hourly forecast (36 from Home Assistant, as before). No weather widget shows the name of its data source: a Home Assistant entity's name (Pirate Weather, Met.no) is no longer the card's place.

LumaTV Home's clock card shows a whole month: weekday initials, six weeks with the days of the months either side dimmed, and today marked by an accent-coloured number on a soft plate, from theme tokens only. The week starts on Monday or Sunday (`clock.weekStart`, Settings › Home › Week starts on; the TV's locale until chosen). A card 560 px wide and 150 px tall or more has the time on the left and the month centred in the rest; a narrower and taller one has the time over the month; smaller ones keep the week strip, and under 260 by 120 px the time alone. Where the grid would have numbers under 15 px (about 200 % text on a card of the usual size) the strip comes back.

LumaTV Home shows the weekday and date ("Monday, November 23") in the top status bar, centred by default, and no longer in the clock card. Settings › Home › Date in the top bar (`layout.statusBar.date`, saved like the profile button's setting) puts it in the middle, at the left or right end, hides it, or returns it to the clock card. The date slides clear of the profile chip, the buttons, the strip and the tuner glyphs, and is left out where no room is clear. It is a static, secondary-ink label that dims with Home's idle dim (`oledcare.dimAfterMin`) and then the screensaver, and hides under Edit, Search and the app pages with the bar.

LumaTV Settings no longer shows half-made pages. From 100 Hz the first open makes the rail and the page a few layers to a draw and stays transparent until both are whole, then shows all of it on one frame; a page or tab chosen while Settings is up is made whole in one draw (no blank body, no rows arriving one by one). The pages' reads (LG's keys, the helper's owners and topics) are asked one page at a time in the quiet after start, so the first open paints values that are already in. A row's value keeps the widest room it has had, so a value that changes does not re-wrap the label or move the rows below, and the draw of an unchanged view tells the compositor nothing.

The Live TV Tuner shares the tuner between channels on the same RF channel: up to 4 viewers (`hdhr.viewers`) each get their own program from one tune, and the tuner is released when the last leaves. Only a request for a different RF channel takes the tuner: a phone or tablet's request then takes it from every viewer and from the TV's own Live TV, where a toast names the device and LumaTV Home takes the screen. Each displaced stream ends with a `Tuner taken by <device>` slate and `/status.json` lists the displaced client and who took it for 60 s; clients name themselves with `?device=` or `X-Luma-Device`. `/status.json` also lists `viewers` (with `rf` and `shared`) and `sameRf`, the channels grouped by RF channel. Plex's recordings share their RF channel and are never displaced. Sharing with the TV's own Live TV is behind `hdhr.shareLiveTv`, off until the probe on the set.

LumaGame's focus draws no border: a focused banner, tile, row or button is raised glass (the wash, a soft sheen and one shadow, lifted and grown) with no light edge or lip around it. The focus edge colour (`glassFocusEdge`) is no longer used by LumaGame; LumaTV Home's own kit still draws it.

LumaGame decodes a game page's backdrop while Home or the Library rests on that game (100 ms of rest, off the frame loop), so the page opens with its art up instead of waiting about 100 ms on the set for the first decode. The Activity card no longer reads "Nothing here yet" under a playtime or a post.

LumaTV Home's dock card responds to focus like the widgets: while the focus is on an app icon the card's glass rises 4 px, grows 3 % and lights on the cards' own spring, and settles back when the focus leaves. The icons stay on whole pixels and the focused icon keeps its own lift.

LumaGame's Activity card puts the newest news title on its own row above the screenshots instead of beside them; it drops the screenshots, not the title, when a large text size leaves no room for both.

LumaGame's menus follow the controller first: the left stick counts as a direction from 43 % of its travel (was 60 %) and lets go at 27 %, so a thumb at the edge no longer chatters; a held direction repeats after 300 ms at 200 ms a step for a nudge up to 100 ms for a full push, quickening by up to 30 % over the next 1.2 s, and easing the stick off slows it at once. The d-pad steps at 100 ms like a full push. Hints show the pad's buttons until the remote is used.

LumaGame moves like LumaTV Home: focus travel, card scale and layers coming in use the compositor's critically damped spring on LumaTV Home's own times (260 ms focus and card, 220 ms layer; the game theme's faster 150/180 ms overrides are gone) instead of a short ease-out, and a press during a move retargets it from where it is.

LumaGame's Home row morphs when focus moves: the portrait cover widens into the wide banner and the banner narrows back into a cover as one box, its window moving on the spring with the neighbours and both pictures cropped and scaled to fill it (cover-fit, on the middle of the art), with the old picture dissolving over the new one in about 75 ms, where the box moves fastest. A change of focus mid-flight turns the morph round from where it is, with no jump. The lit banner grows to 1.07 (a cover 1.03), and the lit glass fades in and out between tiles.

LumaGame has one game page: Down from Home's row opens it (the cards of Home's Down state are gone), the Activity card also shows the newest post, and Back from the page is always Home on the same game.

LumaGame's focus is LumaTV Home's raised glass: no bright line along the top, the wash is the theme's own (5 %, not 9 %) with a soft half-strength sheen, a 1 px soft edge and the one shadow; the control still lifts and grows a little. The theme's selected wash is back at 4 %.

Dolby TrueHD & Atmos passthrough keeps the route a player polls current while the helper waits on LG: during a session a reader thread reads the kernel and a sampler thread publishes the sample every 50 ms, apart from the monitor and its calls to LG, so a player's answer stays about 100 ms old instead of reaching 628 ms (the TV's run 6). A reading more than 200 ms old no longer says the stream bypasses LG's mixer.

Every button in a prompt or sheet has one look: flat dim glass at rest whatever its role, and the focused one alone is raised glass (a 4 % larger pill, 2 px higher, brighter fill with a sheen and a soft shadow, no outline), eased in on the old button and out on the new one on the focus spring (critically damped, 260 ms response, about 270 ms to land, retargetable mid-flight; 120 ms fade with reduced motion). The accent fill of the primary button is gone; a danger answer shows by its ink and a warning glyph, and its ink is kept at 4.5:1 or more on the sheet and on the lit glass in the dark and light looks (it was 3.35:1 in light). The task manager's confirmations open on Cancel, show OK and Back as glyphs beside the buttons, and open and close on that same spring (the dim fades, the card grows from 96 %) instead of appearing and vanishing at once.

Netflix, Prime Video, Live TV, Marquee and Apple TV are kept preloaded in the background (LG's own hidden preload launch), in the order set in Settings › System › Keep apps ready, so their buttons open them in about half the time. Launches wait for an idle Home, enough free memory and no game, pixel refresher or sound; under memory pressure the last in the list is closed first. Marquee and Apple TV need a compositor that holds a preload's window out of sight; on one that does not, they come to the front when preloaded and are left out.

The theme's selected wash (the current place in a pill, the open tab) is 10 % instead of 4 %, as in the mock; the owner approved the stronger light for every Luma app. It is the accent over the raised glass, not a new bright element.

Home's top bar shows an antenna glyph at its right end while a player is streaming from the Live TV tuner, and a chip glyph beside it while that stream is being converted to H.264; no words, 70 % of the bar's ink, and nothing at all while the tuner is idle. Settings › Home › Tuner glyphs puts them at the right (default) or left end of the bar, or turns them off. The helper publishes the state on a `tuner` topic.

LumaGame's top bar follows the mock: its pill is the raised glass's own colour with a 1 px edge (it was a see-through tint), the places are semibold with the Lucent house, library and search marks, items sit 4 px apart, and the places that are not current read at 90 % ink. The pad's LB/RB marks show only while the focus is on the bar, not at rest. The avatar at the right is the signed-in Steam account's profile picture (a 64 px picture the Steam engine caches, at most 64 KiB, https from steamstatic or akamaihd hosts only) with the word Menu beside it, and a person glyph when signed out or offline. All static; the pill is darker than before, never brighter.

LumaGame's Home shows the focused game as a wide capsule of its hero art with tall covers beside it, low on the screen, and the Down state's cards sit lower.

The Live TV tuner's log tells how each client stream is sent: a line every 10 s and at the end (bytes a second, longest gap between writes, bytes still queued in the socket), a warning when a write comes more than a second after the one before it, and, at each slate-to-station splice, the first picture and sound times against the last slate picture and the bytes written in each 100 ms of the next 6 s.

Camera pop-ups alert only when a detection newly starts: a repeat of the same class on the same camera stays quiet for the cool-down (default now 10 min, set in the Cameras plugin page), and a source that keeps reporting it (a stuck sensor) restarts the window each time. Other classes still alert, `other` (visit) never does, and every event is still listed.

Audio passthrough arms for a player in a webOS app jail: the helper recognises the player's `/dev/lg/aren0` by its device number, since a jailed player's descriptor reads under `/var/palm/jail/<app>/` from the helper and was counted as no renderer (Marquee's TrueHD arm was refused with "holds 0 /dev/lg/aren0 descriptors"). The renderer-closed wait on release matches the same way.
The task manager's numbers are a header of small glass pills across the top instead of a card at the bottom, each with a flat picture that follows the theme: a bar per CPU core, a segmented bar for memory, a ring with a disc that grows for the GPU, a thermometer for the temperature (muted below 65 °C, the theme's warning colour from 65, its danger colour from 80). The pills come from a small list, so a new reading is one entry; they wrap onto a second row at large text, and the cards are centred in the room under them.
The Live TV tuner changes channels faster: each channel's PAT/PMT is kept (in `tuner/channels.json`) and a tune routes from them at once while the live tables are checked, and a channel on the RF channel the last stream left is read without playing or waiting for a lock again. A moved program is routed again before its picture, and a cached one that brings no picture is forgotten.
The task manager uses LumaGame's hook: Quit asks it to end the session and closes it the ordinary way only if it is still there after 3 s, and its card takes LumaGame's own last UI frame as its picture (a black frame leaves the icon card; a video on the hardware layer is not in it).

Holding Back for 0.6 s opens a task manager from anywhere, including over a hung app and over Home. It lists the running apps as cards with their last picture, shows the TV's memory, per-core CPU, GPU and temperature (sampled only while it is open) and has a System sheet: Restart LumaTV, LG Home and Restart TV, each behind a confirm (Restart TV is refused while the panel's pixel refresher runs). OK switches to an app; a swipe or Quit closes it, a hung one at once. A silent interface is restarted once; if it does not come back, or is absent, the compositor draws a basic version itself. `lumatv-sm` rescues a frozen compositor: Back held 3 s restarts LumaTV and keeps a crash bundle, held 10 s hands the TV to LG Home. The focus on a card is raised glass with no outline. A single Back on Home does nothing and a Back hold never reaches the app; the old 1 s Back-hold exit and the `remote.recents` setting are gone. The screen is transient: it closes after 45 s without a key, and its basic version is the theme's panel colour at 0.96 alpha.

LumaGame answers LumaTV's task manager on `/tmp/org.nphil.lumagame/hook.sock`: `quit` ends the session through LumaGame's own clean exit, and `snapshot` writes the last UI frame as raw RGBA to one overwritten file for the task manager's card (a stream on the hardware layer is not in it). The socket and the file go when LumaGame exits.

LumaGame's Home, Game page and quick menu follow the rework. Home is a Spotlight of one game over its art above a row of recent games; the Game page has Activity, Community, Media and About cards, each opening a section, reader or chooser as a layer that Back closes one at a time; the quick menu is a drawer from the right with Quick settings in it. Focus everywhere is Lucent's raised state: the control lifts and grows with the focus wash, a lit rim and one shadow, with no underline. At 200 % text cards drop secondary content rather than overlap, modal hints sit in their own row, and one day ago reads Yesterday.

LumaGame plays a game's trailers and community videos in place: OK on a video still opens the frame app over the still's card (at least 480×270) with YouTube's official embed or the Steam trailer's HLS stream, served by the LumaTV server at `https://lumatv.nateshome.net/player/`. OK, Left and Right play, pause and seek; Up fills the screen and Down returns to the card without a reload; Back closes it and focus returns to the still. A paused video closes after 90 s, an ended one at once, and a video YouTube refuses shows "Not available here" for 5 s. The mute mark keeps off the player while it fills the screen, and LumaGame clears its page under a full-screen player. YouTube videos play with sound and without captions.

LumaGame's Library is a filter panel beside five covers across. The panel holds Search, the Show views with their counts (All games, Favourites, Recently added, Ready now, each collection, Hidden while a game is hidden) and the Refine rows (Plays on, Genre, Sort), each opening a list from the left. Search is the same page with six-wide keys where the panel stands, and the results change with each key. Only the focused cover has a caption, and only a game that cannot start now carries a mark. The filter chips, the refresh chip and the separate sort and genre sheets are gone. The page stays within 37 display layers in every walk: the panel's words share one layer, the keys are one layer with a wash under the focused key, and only the cover rows on screen are drawn.

LumaGame's Settings is a rail of five places: Accounts and PCs, Picture and stream, Controllers, Appearance and System. The theme picker, Diagnostics, About, the controller lab, GameSir and Leadjoy open as panes of their place. Steam's page adds News and reviews and Mature game pages switches (both off by default), and signing out or removing a PC asks first, in a danger dialog whose focus starts on Cancel. A sign-in step that waits shows the QR or code on an opaque sheet with a countdown ring and the time left, with nothing to press: Back cancels, and when it ends the page that began it is still there. The Featured game size setting is gone with the old Home. Settings stays within 44 display layers in every walk: each panel's words share one text layer, the keyboards draw their keys as one layer with a focus wash, the lab's readings are one layer each, and dialogs and their buttons take no backdrop.

The voice engine takes the TV's own sound out of the far-field microphone before the wake word hears it. The TV's mixer capture is lined up with the microphone by cross-correlation (the receiver's HDMI path adds a delay of hundreds of milliseconds, so it is found, not assumed) and run through the Show's echo canceller. Until the lock takes at least 3 dB off within 8 s, and whenever the reference stops or comes too late, the microphone passes unchanged and the wake threshold rises with the TV's level as before; the threshold relaxes only by the ERLE actually measured. `Status.echo` reports the state, the lag and the ERLE, and `Status.duck` is set while the TV is loud and nothing is being cancelled. On a synthetic room echo 400 ms late the canceller takes off more than 20 dB and a person's wake word still fires over it. Not yet measured on the TV.

The Live TV tuner answers `GET /auto/v<channel>?transcode=<profile>`, the HDHomeRun EXTEND's request, with H.264 made by the TV's own video decoder and encoder: `mobile` (at most 1280x720 at 3.5 Mbit/s), `heavy` (the station's own size) and the `internet540`, `internet480`, `internet360` and `internet240` profiles, with the station's AC-3 sound passed through. It is off until the owner switches on *Make H.264 for players that ask* in the plugin's settings, whose page says whether the converter is ready, converting or paused. The converter runs only while Home or LumaTV is in front and no other program holds a video decoder, and gives way within a second when an app takes the hardware. A request it cannot take (a station that is H.264 already, an SD 16:9 or anamorphic HD picture, a converter that fails to start and then rests for a minute) is served as the station sends it, MPEG-2 byte for byte; one that fails mid-stream ends the stream and the client's next request is MPEG-2. With the setting on, an unknown profile is answered `802 Unknown Transcode Profile`. `docs/plugins/live-tv-tuner.md` has the profiles and `docs/research/hw-transcode.md` the measurements.

`lumaxcode` (`helper/xcode`) is the engine that shares the TV's one hardware encoder: jobs with an access-unit source and a sink, a child process each, restarts with backoff, a pause after repeated failures, and holds that take the hardware from every job at once. It has no LumaTV code in it, so it can ship in a standalone homebrew app; the helper's `xcode` module is its glue (the foreground-app gate, the child program's file, the shape guard).

`lumatv-venc xcode` is the hardware child of the on-TV transcoder: MPEG-2 or H.264 access units go in on a pipe, H.264 High units come out, made by the TV's own decoder (`/dev/video21`, pictures kept in contiguous memory) and encoder. It scales a picture larger than the requested size on the CPU, on NEON (1920x1088 to 1280x720 takes 5.5 ms on the set, 15.9 ms with plain loops, the same pictures byte for byte), patches the stream's level from the encoder's 5.1 to the real one, keeps every Nth picture on request, and ends with a distinct exit status for each failure. On the set it turned 720p60 MPEG-2 into 720p29.97 at 3.5 Mbit/s at 9 ms a frame (44.6 dB against the source) and a 1080 picture into 720p at 58 frames/s flat out, 17 ms a frame (31.7 ms before the NEON scaler); interlaced MPEG-2 arrives as the top field with the other lines interpolated. `lumatv-venc tapopen` sets the capture plane before it asks for buffers, as LG's library does, which clears the `REQBUFS` ENOENT: the display plane gives buffers at 960x540, 1280x720 and 1920x1080 (no frames are read yet).

A Voice assistant plugin, off until the owner switches it on in Settings, Sound. Switched on and paired with Home Assistant (the page opens a five-minute window in which Home Assistant adds the TV like any ESPHome device), the TV's microphone listens for "Okay Nabu" or "Hey Jarvis" on the TV itself, and what is said after it goes to the owner's Assist pipeline; nothing is sent or kept before the wake word, and the microphone is never opened while the plugin is off or not paired. The turn is shown on the screen (the microphone's state, what was heard and the answer, and what other Home Assistant assistants in the same room hear and say), and the answer is spoken except from 01:00 to 07:00 (changeable), when it is only shown. The plugin closes the microphone if LG's audio processor resets while it is open. `POST /v1/voice-assistant/selftest` plays a recorded wake phrase through the same path (loopback only, and only while `voiceAssistant.selftest` is set in helper.json). The TV's own sound is taken out of the microphone by the echo canceller, with the TV's mixer capture as its reference (about 13 dB measured on the TV); the microphone's buffer is 8192 frames, because 2048 stalls the capture after about 3 s. Limit: voice search on the remote's mic key finds the microphone busy while the assistant holds it, and its default capture still uses the 2048-frame buffer, untested for the same stall. See `docs/plugins/voice-assistant.md`.

LG's pixel refresher is now read directly: `pnwash/state` starting with 2 means a run is in progress, and the helper's push of the raised run count ends it; the 15-minute cap stays as the fallback, and the old guess from standby time applies only while the file says nothing. While a run is going, the helper refuses the assistant's wakes and the phone remote's power-on, `tools/lumatv compositor on` and `restart` refuse, `tv_install.py` writes nothing and stops between steps, a staged apply waits (a boot apply never does), and the TV gate and the native-Home probe do not wake the set, each with a plain reason. `GET /v1/panel/refresher` answers `{running, since}` for anything else that wants to ask. The helper's guard is now on unless `oledcare.refreshGuard` is set to false, and the shipped theme and Settings page say so. Not yet checked on the TV.

The Steam engine can read a game's community pages for the app to show: the review score and the most helpful reviews, news, how many play now, how rare each achievement is, the store's pictures and trailers, the hub's screenshots, artwork and videos, the discussions and guides, and the posts of one discussion. The data is available to the UI through the new `Community` and `CommunityThread` requests and is not shown anywhere yet. Each part is present or absent with a reason (empty, unreachable, unreadable or age-gated), so a page Steam changes costs only its own part. Text arrives as plain text and cut to a length, nothing is fetched until the app asks, and an answer is kept in memory for ten minutes and never written to disk. A failing network or a Steam that asks for fewer requests stops the remaining calls. Not yet checked on the TV.

LumaGame's Steam sign-in is made as the Steam mobile app instead of a desktop client. Steam renews an access token over HTTP only for a mobile app's refresh token and refuses a desktop one with error 63, so the library worked only until the first access token ended and then asked to sign in again. A renewal answered with error 63 now retires the saved sign-in like error 15 does, and a sign-in saved by the earlier flow is retired with one request to sign in again, by QR, instead of failing against Steam each time. Not yet checked on the TV.

Home's dock closes up at once when a tile is hidden by the theme or removed from LG's launch points: a tile that moved onto the key of a removed neighbour lost its group and vanished, leaving an empty slot, and the Apps library kept the old hiding. The focus stays on its app, or on the tile that took the place of the one that went.

LumaGame and the camera feeder no longer write core dumps: a crash left a 160 to 290 MB `core.<pid>` in the app's install directory, which nothing removed and reinstalls kept. The previous run's log stays beside the current one as `feeder.log.prev`, so a crash's panic message survives the relaunch.

No LumaTV process writes core dumps any more: the compositor, the UI, the helper and its children, the surface-manager shim, the memory manager, the home stub, the card launcher, the ssgw gateway's accept stub and the shell tools the boot hook and the web app start set the core limit to 0 as they start (`setrlimit` in code, `ulimit -c 0` in shell), and the crash bundles stay. The state directory's log, shared by the `mm`, `ssgw`, `store` and `sysbus` tools, keeps its last 300 lines, and each helper start removes retired logs of earlier builds that have not been written for a week and rollback `*.bak` copies beyond the newest two or older than a week. Not yet installed on the TV.

The old GeForce NOW app and the LumaGame native proof are gone; LumaGame streams GeForce NOW. `lumatv gfn` and the package's `payload/gfn` are removed with them.

Settings' first page, Privacy, shows its rows at once instead of after about 4.6 s: the helper's privacy menu spent 4.4 to 4.8 s of that in `declutter.sh status` (the menu's other reads take about 0.15 s), so it now serves the last reading of the tool, refreshes it in the background when it is more than 10 s old and after a group switch, takes the first reading 30 s after the helper starts, and says `"stale": true` while a refresh runs, on which the page reads again every 2 s. Not yet verified on the TV.

Holding the remote's Input key for a second opens LumaTV's own input picker instead of launching LG's Home Hub (`com.webos.app.homeconnect`); when the picker cannot be shown, nothing opens, and a hold whose press already showed the picker does not show it a second time.

Dolby TrueHD & Atmos passthrough (id `audio-passthrough`) is a new plugin, off until it is enabled at Settings › Sound › Dolby TrueHD & Atmos passthrough, that sends Dolby TrueHD from Marquee to the receiver over eARC. A player arms it with its process id, its renderer's graph tail and the decoder input (ADEC) LG granted that renderer; once the stream has flowed for 3 s the helper connects that decoder to the main output, and it puts everything back when playback stops, the app exits, the route is lost, the TV goes to standby, the plugin is switched off or the helper stops. The restore is compared with what the session found (the decoder's connections and mute in the audio service and the kernel); the next session is held off while an audio task is stuck in the sound card's control lock (a reader, or the writer that closing a control file takes) or LG's HDMI input service does not answer a ping. An HDMI input that LG starts on the same decoder ends the session and is left alone, a restore the helper's exit cut short is finished at the next start, and every read or write of LG's sound driver files has a deadline: a driver that does not answer shows as "audio driver busy" and is asked again, never as a firmware refusal, and a mix write that was made but not confirmed keeps its journal until the restore is. The reading a player polls (`ageMs`) is refreshed about every 50 ms while the helper waits on LG, and the route answer names the session's decoder (`adec`). Only LG C4 firmware 33.22.52 is accepted. The route is the new `audiopass` crate, ported from `dts_restore_plus` (LGPL-2.1-or-later). The plugin writes one journal of about 250 bytes and one log line per session, and nothing else that grows, and its child processes set their core size to 0. The page adds no animation and no long-dwell element. Not yet accepted on the TV.

A screen the UI makes (a commit of 64 operations or more) is drawn when its commit arrives, outside a run of frames, even with a flip in flight: it is drawn into the free page and goes out when that flip lands. It waited for the idle tick before, and the Apps grid's first frame, 10 ms to GPU done, missed the refresh after the feedback frame's flip in most of the frames the 120 Hz gate dropped (about 3 a run on 2026-11-22). `ctl arrival on|off` switches it without a restart and `ctl status` shows it as `ui.arrival`. Not yet frame-gated on the TV.

The Home wallpaper no longer makes its two gradient scrim plates when the theme's scrim is no darker than Silk's, which holds for both shipped modes: two full-width layers fewer in every Home and Apps frame, and an Apps open of 44 layers and 6.6 million pixels of layer area instead of 46 and 8.7 million, with the same pixels on the host. Not yet frame-gated on the TV.

The input picker lists, under the HDMI tile of an AV receiver, the receiver's own video inputs by the names it gives them, with the one it is playing marked; OK on one launches the port and switches the receiver to it. A device that HDMI-CEC names after an input shows its power there, and Settings has a switch per receiver input to hide it. This needs the Denon receiver plugin; with it off the HDMI-CEC devices behind the receiver are only named.

Auto brightness learns OLED pixel brightness separately for each profile. Repeated manual corrections at similar room light and local times distinguish morning from evening, games from movies, and playback from browsing. Learning adjusts the SDR backlight, not the picture’s black level; HDR and Dolby Vision remain untouched. Within one sitting the last choice replaces earlier ones, so passing above the limit on the way to a lower level raises nothing; a changed habit takes over after three or four days.

Steam QR sign-in uses the access token returned with approval and checks once more before declaring a code expired. A replacement polling ID no longer depends on receiving a new QR image at the same time.
The Steam integration page clears an earlier sign-in warning after account approval. Unrelated errors remain visible.

LumaGame's full statistics overlay no longer crashes when a latency-bar segment is narrower than its rounded ends. The launcher also reports the UI's exit code to webOS instead of recording failed exits as successful.

Helper tests inspect the plugin environment and broker socket without forking under the 64-process limit. The Hue test bridge drains the stream before checking its final colour, and tuner tests create executable fixtures without launch retries.

The offline VRR rehearsal tools distinguish stock playback recovery from firmware-load evidence and exact display-routing readback. The host can replay the retail reference and timer routines through interrupted handback without changing the TV.

Each connection `ssgw-accept` gives to LG's gateway instead of the Rust gateway on port 3001 is now recorded under `/var/lib/lumatv/ssgw/fallback/`: the reason (no run directory, nothing listening, no ready byte within 200 ms, closed without one, an untrusted socket or directory, a failed hand-over), the run directory's mode and owner, whether `accept.sock` and `control.sock` exist, the boot id and the time. Fall backs for the same reason within 5 minutes share one file with their first and last time and a count, so Home Assistant retrying against a stopped gateway leaves one record, and the newest 16 files are kept across helper restarts. The helper logs the newest as `ssgw: ...` when its count changes and the plugin's page shows it; nothing is sent to the phone. Connections the gateway takes leave no record. Tested with the real `ssgw-accept` binary; not yet checked on the TV.

LumaGame has a "Refresh libraries" action on Home, in Library (last chip) and on each signed-in integration's page. It re-fetches the libraries of every linked account and shows honest progress ("Refreshing GeForce NOW...", with the seconds waited after 3 s), then "N new games", "N removed", "Up to date" or the failure in plain words (network, signed out, too slow); the result clears itself after 12 s so no notice stays on the panel. The catalog rebuilds around the focused game, so focus and history stay. GeForce NOW first asks the service to re-check the stores linked to the account (`account.connections.sync`, accepted only with HTTP 202, then polling `sync.status` for up to 135 s) and only then fetches the library; this call is proven against the engine's fake core only, not a real account. Steam keeps `Model::refresh_accounts(force, out)`. The automatic refresh (app start, return from a stream) is throttled to once per 300 s per engine, and coming back to the foreground after more than 30 minutes refreshes quietly. Engines gain the `store-sync` feature, the `refresh` progress event and the `network` and `sign-in` error codes.

LumaGame's game page now shows real data from public sources that need no key, and hides every section with nothing to show (the "Achievements: Not available" tile is gone). Sections: Overview (player reviews, Metacritic, release, achievements, play time, the last two weeks), Achievements (names, icons and how rare each is), News, Media (trailers open in the TV browser on OK, never autoplay), Details (developer, publisher, Steam Deck status, PCGamingWiki facts such as HDR, ultrawide and controller support, with credits). Sources: Steam store `appdetails`, `ISteamNews`, the global achievement percentages, the Steam Deck compatibility report, the review summary (the store page when the JSON endpoint redirects), and PCGamingWiki via its MediaWiki `parse` API, used only when its page names the same Steam app id or has exactly the game's title. Non-Steam games get the PCGamingWiki facts and any Steam data their ids carry; IGDB fills gaps when its keys are configured. A signed-in Steam engine adds the owner's own unlocked achievements and two-week play time (untested with a real token). Page data is fetched when a page opens, and for a tile that rests in focus for 0.7 s, paced to one request per second per host and kept in a 16 MiB disk cache that serves stale copies offline (fresh for 7 days).

GeForce NOW's Stream settings have an experimental Cloud G-SYNC toggle, off by default. On, the session request asks the service for Cloud G-SYNC and Reflex and the stream setup leaves out the fixed 120 fps encode request (`fakeEncodeFps`, `fbcDynamicFpsGrabTimeoutMs`) the official TV app sends; a service that refuses the request gets the previous setup. Each stream logs one `NVST cloud-gsync` line: the setting, the request echo, the service's `finalizedStreamingFeatures` answer (`absent` when it sent none) and the pacing attributes of its offer and of the reply. NVIDIA offers Cloud G-SYNC only in its Windows and Mac apps, and the TV's decoder timer stays at 120 Hz, so an accepted variable cadence may judder. Untested on the TV.

GeForce NOW's idle disconnect is handled. While the service's countdown runs (about a minute; timer 4 of the stream's control channel, the one the official client shows as its idle warning), a prompt "Still playing? Session ends in 0:59 · Press any button to keep playing" shows at the top centre in the theme's veil, below the stats strip when that shows, and goes when the service clears the countdown; a remote or keyboard press sends the service one input so it counts as activity, a controller's own input already does, and nothing is ever sent on a timer. When the service ends the session for inactivity the app returns to the game's page with "GeForce NOW ended the session after inactivity.", the seat is released so the next launch works at once, and `session_end` logs reason `idle`. The prompt is a veil as dark as the stats strip, present only for the countdown, and moves only by its digits changing once a second. Not yet checked on the TV: the idle end's code is taken from OpenNOW's and the official client's mapping, and a countdown that runs out before the stream drops counts as idle even if the code differs.

LumaGame has a Steam integration (Settings › Integrations › Accounts, off until enabled) that adds Steam's last-played time, play time, genres and tags to games another engine lists, matched by Steam app id. Sign-in is a QR code scanned in the Steam phone app: no password or key is typed on the TV, and the refresh token is kept in `engines/steam/token.json` (0600). Steam's data and the TV's own history merge into one order: Continue, Most played and the Library's Recent and Most played sorts use the latest play and the longest play time anywhere (never a sum), the game's page names whose figure it shows, and genres from every source join under one label for the Genres row and filter. GeForce NOW's last played, favourite mark and genres merge the same way, and a service's favourite joins LumaGame's own in the Favourites row and filter. Steam Favorites and collections are not read: Steam serves them only over its own connection protocol, not its HTTPS interface. The library refreshes when the integration is enabled, at app start and after a stream (at most every five minutes), and is served from a bounded disk cache when Steam is unreachable. Untested on the TV and with a real Steam sign-in.

GeForce NOW sessions now report whether the service granted HDR. The core read the accepted mode from the echo of its own request, so a refused request still looked accepted: the TV was put in HDR for a stream the service kept at SDR, and "SDR: GeForce NOW sent no HDR" and `hdr_missing` could never appear. It reads the response's `monitorSettings[0].sdrHdrMode` first, as NVIDIA's own client does, and `negotiatedStreamProfile.enableHdrSource` says which one answered (`server` or `request`). The engine also sends complete HDR display data (1000-nit peak, 200-nit frame average, 0.0005-nit black, P3-D65 primaries; reference values for the LG C4, not measured) in place of the bare luminance defaults. Whether the in-game HDR option in Hogwarts Legacy and Cyberpunk (Steam) is selectable again is not yet checked on the TV.

GeForce NOW's `stream_format` diagnostics event now carries the colour tags the video stream itself declares: `"vui":{"primaries":9,"transfer":16,"matrix":9,"full_range":false}` (H.273 code points: transfer 16 is PQ, 18 is HLG, 1 is BT.709, 2 means the stream names none). The streamer reads them from the HEVC SPS or AV1 sequence header of the first keyframe, and again only when they change, and the engine passes them on; H.264 streams carry none. When HDR was wanted and declared but the transfer is neither PQ nor HLG, `hdr_missing` is logged with `why: service_sent_sdr` and `stream_format`'s `sdr` reads the same, which tells a stream the service really sent in SDR from one that is HDR while a game's own HDR option stays greyed. The event only reports: decoding, forwarding and timing are unchanged. Not yet checked on the TV.

GeForce NOW sessions put the TV in the HDR mode the stream's own colour tags name, not the mode the service answered. PQ (transfer 16) is HDR10, HLG (18) is HLG, and anything else, BT.709 and "unspecified" included, is SDR; a stream whose tags cannot be read (an unreadable parameter set, or H.264) stays SDR. The feeder is loaded with HDR armed and no metadata, and the streamer sends the metadata ahead of the first keyframe, so the mode is entered once, with the first frame. A later change from one HDR mode to the other, or from SDR to either, goes through the feeder's HDR update, which re-enters the panel's HDR mode and has been reported to drop a high-frame-rate stream to 60 Hz (`docs/research/rea-firmware-result.md`). Tags that turn SDR after HDR load the feeder again, once per change and before the keyframe that carries them, because the feeder cannot leave an HDR mode otherwise and SDR frames shown in it would be brighter than the owner's SDR level: it is the first load's own LOAD on the open connection (HDR armed, no metadata), logged as `hdr: ... loaded again after N ms`; video and audio pause while the pipeline starts, frames still waiting for their release are dropped and reported, the feeder's frame counters start again from zero, and a load the feeder refuses ends the session. The declared stream (`StreamInfo.hdr`), the SDR reason and `stream_format` follow the tags once the first keyframe is read, a moment after Running, and show the service's answer until then; the `hdr_missing` for a service that sent no HDR waits for the tags. The core also keeps what the session request asked for as `requestedHdr` (its `sdrHdrMode` was 1), and the stream setup's ANNOUNCE asks for HDR (`dynamicRangeMode:1`) whenever the request did and the stream is 10-bit HEVC or AV1, even when the service answered SDR; before, the ANNOUNCE followed the answer alone. The SDR reason separates a request that carried no HDR ("SDR: HDR was not requested", `sdr: client_sent_sdr`) from a service that sent none (`service_sent_sdr`), and the streamer's log shows the tags beside the answer (`hdr:`, `nvst-color`). Not yet checked on the TV.

GeForce NOW has a Stream setting "Client identity": "Linux PC (current)", the default and unchanged, "LG webOS TV (official LG app)" or "Windows PC (official GFN app)". Hogwarts Legacy at 4K 120 HEVC asked for HDR (`sdrHdrMode` 1 in the session request, `dynamicRangeMode` 1 in the ANNOUNCE) and CloudMatch answered SDR, so this tests whether the answer depends on who the request says it is, one session per identity. The LG identity changes only the user agent (the TV's web view), `Content-Type` (`application/json`), `nv-client-type` (`BROWSER`), `nv-device-os` (`WEBOS`), `nv-device-type` (`TV`), `nv-device-make` (`LG`), a new `nv-browser-type: CHROMIUM`, the removal of `x-nv-client-identity`, and the create body's `enhancedStreamMode` (0 to 1), on every CloudMatch request of the session; the catalog, subscription and LCARS requests keep the desktop headers that select the account's 4K 120 entitlements. The Windows identity changes only the user agent and `x-nv-client-identity` (`GFN-PC/30.0 (Windows NT 10.0) BifrostClientSDK/4.9 (38495286)`), `nv-device-os` (`WINDOWS`) and the create body's `clientPlatformName` (`Windows`); its `nv-client-type` (`NATIVE`), `nv-device-type` (`DESKTOP`) and `nv-device-make` (`UNKNOWN`) are the desktop request's already. Its OS token, its unknown make and model and `DESKTOP` (a laptop may send `LAPTOP`) are assumptions, since the build tokens come from an official Mac request and no Windows request was captured. The request keeps its NVST/RTSP transport fields and its resolution, frame rate and HDR mode (the LG app's own `nv-client-streamer`, `clientPlatformName`, `sdkVersion`, `streamerVersion` and `secureRTSPSupported` select WebRTC, whose request carries no HDR), and `nv-device-model` stays `UNKNOWN` because the LG app's value, its launcher's CPU name, is not known. A running session keeps the identity it was created under for its polls and its end; a resume takes the setting as it then stands. The core logs `CloudMatch session created as the <identity> client: hdr requested ..., hdr in the response ...` once per session. Risks: the service may grant less than 4K 120, answer or refuse a browser client on the classic transport (no real client sends that pair), and an unusual identity on the account may be noticed, the Windows one from a Linux build included. The field list and its sources are in `gfn/engine/patches/opennow-core.md`. Not yet checked on the TV.

GeForce NOW's stream mode now follows the service's answer. The session profile held the request's echo, so an LG-identity session whose TV ended at a 1080p 60 source mode still showed 2160p 120 in the stream menu and the feeder's load line. Its resolution and frame rate now come from the response's own `monitorSettings[0]` when it carries them (`resolutionSource` and `fpsSource` are `server`, `request` or `unreported`), and the stream's announce, the feeder's load, the pacer and the stream menu follow; a frame rate the client cannot ask for stays the request's, since the decoder check would refuse the stream over it. The core's session line no longer reports the echo as the response's HDR answer (`hdr in the response` is `true`, `false` or `unreported`), and a second line when the stream is prepared (`CloudMatch session ready as the <identity> client: the response says resolution ..., fps ..., hdr ...; the stream is set up for ... at ... fps`) shows what the response said of the mode beside what the stream uses. In the TV run of the three client identities only the Windows identity was answered with HDR (HDR10 at 4K 120), and its tags turned SDR about 16 s in, about when Steam's Big Picture gave way to the game; whether the game's own HDR option can then be switched on, and how the feeder's SDR-to-HDR update behaves (the 60 Hz drop in `docs/research/rea-firmware-result.md`), is not checked. Not yet checked on the TV.

LumaGame's Compact stats overlay now appears in a running game; it was drawn but then discarded by the cull that drops scrolled content behind the top bar, which any layer shorter than 150 px at the top of the screen fell under, so only Full showed. The overlay layers are exempt from that cull, and a test plays a session in both modes at 100% and 200% text. Both stats modes are redesigned to name the problem. Compact is one thin translucent strip at the top right: a coloured word (Good, Network, Host, TV or Controller) for the worst current bottleneck, the frame rate, a frame-time sparkline and the end-to-end latency. Full is two columns of grouped sections, each with a graph or bar and a one-sentence verdict: a stacked latency bar (controller, network, host, TV, panel), frame times against the target, jitter with loss, bitrate against the requested cap, TV and controller. The cause comes from the existing readings (packet loss, jitter, round trip, encode time, frame gaps, drops, refreshes, controller report gaps) with documented thresholds and hysteresis. Decode time and scan-out are not measured, so they show no leg; unavailable readings show a dash.

LumaGame's Compact and Full stats overlays now rest the panel: after 20 s on screen the overlay dims to 60% of its usual strength (never brighter than before), and every 60 s it steps 0 to 12 px left and down within the top-right safe area, through six fixed positions. Switching the mode starts the 20 s again.

On the game page in the light theme the tab labels and the status line below the Play buttons were faint when the "Favourite on ..." chip row pushed them onto the fade at the foot of the hero art. A row that would sit across the fade now starts below it, and the status line takes the ink of what is behind it.

LumaGame's controller hints draw the face buttons as printed on the GameSir Cyclone 2 (thin white letters on black) and the Leadjoy Xeno Plus (dot-matrix letters), in the theme's ink and canvas, picked from the pad's kernel name; Settings › Controllers › Button labels overrides it, including a PlayStation set. The names the TV reports are not yet read, so detection is not yet checked on the TV.

GeForce NOW starts a new game right after the game was ended from inside it. LumaGame never released the finished seat in OpenNOW's core, which refuses every new launch while it holds one (`session_update_busy`), so each play failed after 0.6 s until LumaGame was restarted (2026-11-22, Doom). The seat is now released when the far side ends the game, and a failed launch ends with the engine's error code in its message, which the screen shows and `session_end` logs as `code`. Not yet checked on the TV.

Multi Link is an off-by-default plugin under Network › Wired. Supported apps can receive parallel downloads over Ethernet, USB Ethernet and saved Wi-Fi while controls retain the wired route. Connection preparation is journalled and restored on disable, standby and helper exit; its page reports observed traffic rather than promised link speeds. Marquee integration is specified separately. The plugin and its page are not yet accepted on the TV.

The quiet installer replaces `tools/lumatv` and `tools/compositor.sh` again: any change to them failed with an undefined `do_tool` before anything was written to the TV. They are now backed up, swapped atomically, checked on the set (hashes, syntax, `helper status`) and put back, then read back from the TV, when a check fails or a swap's outcome is unknown; a file that cannot be restored is reported as such. Tests drive the real install path and fail when any function it calls is undefined. Not yet checked on the TV.

Helper and interface updates no longer require a compositor restart. Display updates are staged for the next boot by default. A boot update blocks further installs and keeps its rollback copy until a manual check on Home confirms video output. Not yet checked on the TV.

Auto brightness learns the owner's own levels. A value set by hand while it is on is kept, and a run of changes left alone for 5 seconds counts as one correction (20, 25, 30, 25, 20 in a row is one: 20 at that light); it replaces the single-point fit of the curve with a personal curve per picture mode, through the owner's corrections over the default curve. A correction moves its own light and fades over the next lux factors (a 20 at 1 lux leaves 30 lux and up alone), the curve never falls as the room brightens and never rises above the mode's level, and a newer correction replaces an older nearby one that disagrees. Corrections weigh half after 14 days and at most 200 a mode are kept. Each correction also belongs to the app in front and to whether that app was playing full-screen video, so Home, an app's browsing and its playback can settle at different levels; an app with one correction follows the shared curve partway, a few consistent ones make it its own, and a correction within 3 seconds of the app in front changing is not counted unless repeated. The points are kept in `autobright-learned.json` beside the journal, written atomically; a damaged file is the default curve. Settings › Picture shows "Learned from N adjustments across M apps" under auto brightness with a "Reset learning" action (`POST /v1/autobright/reset`). The ceiling, the ramps, the hysteresis, the HDR and game holds and the journal are unchanged. Not yet checked on the TV.

Quick Settings' header is one row of badges: size, frame rate, display refresh, VRR and Dolby Vision, HDR10+, HDR10 or HLG, on the sheet's whole width and never wrapped. A row too narrow for all of them closes up the chips, then drops VRR, the refresh and the frame rate in that order, keeping the range and the size; the time moved to the bottom right of the foot, beside "All settings". The refresh no longer reads "Measuring": the reader restarted its interval on every video change and every opening and discarded any interval over 3 s, so it could stay unsettled; it now keeps the last reading until a new one replaces it, measures the interval that really passed, and shows nothing when the display has no rate. Not yet checked on the TV.

A video app in front (Netflix, Prime Video, YouTube, Apple TV, Disney+, Max, Hulu, Peacock, Paramount+, Marquee, Plex, Jellyfin, Crunchyroll and the live-streaming apps) now uses the video picture mode for the whole time it is in front, menus included, after 1 second; Home or another app brings the LumaTV mode back after 3 seconds. `apps.video` in a profile's theme.json (`{"add": [...], "remove": [...]}`) edits the list. In any other app, a film scaled to fit the screen at any aspect ratio (4:3, 2.39:1, portrait) counts as full-screen video, while a top billboard, a small preview or a corner window does not. Not yet checked on the TV.

A diagnostics-only timing capture shows whether each GeForce NOW frame's source identity and RTP timestamp survive to the player's `play()` call. Saving Settings › Diagnostics enabled, with a valid server and topic and at Trace, asks the engine's streamer and the feeder for one 10 s capture of the next stream; each writes `<app data>/vrr-capture/<nonce>-streamer.json` and `-feeder.json` (header: build id, codec, resolution, fps, RTP clock, frame pacing, omission, eviction, unmatched and reset counts) after the window, off the frame path, into preallocated rings that mark overflow instead of waiting. Capture off costs one branch per frame site; PTS, pacing and the wire protocol are unchanged. `game/vrr-probe/analyse_capture.py` joins the two files by epoch and wire key. Decoder completion, the selected frame and optical times are not captured. Not yet checked on the TV.

GeForce NOW video can be stamped with the sender's own time instead of the TV's handover time, off by default (`LUMATV_GFN_SENDER_TIME=1` in the engine's environment). With it on, the engine sends each unit's RTP timestamp and clock in a new `VIDEO_CLOCK` message (feeder message 14, protocol version unchanged; an older feeder logs it as unknown) just before the VIDEO, whose key stays the identity that `ACCEPT` and `DROP` name; with it off nothing extra is sent and the player's timestamps are unchanged. The feeder stamps the first picture of an epoch as before and adds the sender's elapsed time, across the 32-bit RTP wrap. A load, flush, hold, reported gap, step back, clock-rate change, or a stamp more than 30 ms after or 50 ms before the default one starts a new epoch that never stamps back. That window is the bound on the audio/video offset: audio stays on the TV's feed time, and the server's own audio/video relation (RTCP sender reports) is not read, so there is no sender-side anchor. Replayed on the Doom 4K120 capture (`game/vrr-probe/replay_sendertime.py`), 1,201 of 1,201 intervals fall within 1 ms of the sender's (625 today), the largest error 0.989 ms (9.1 today). Not yet checked on the TV: audio alignment, what the player does with the new stamps and variable refresh.

The GeForce NOW streamer records the RTCP sender reports it sees, per audio and video track, as a diagnostic that changes no PTS, pacing or wire byte: the count and cadence, the first and last NTP/RTP pair, how many reports carry a known NTP time (`usable`) and whether both tracks have been heard, read or usable (`coverage`) go into the timing capture's `<nonce>-streamer.json` (`sender_reports`) and an `NVST rtcp-sr` log line every 10 s (each report with `OPENNOW_NVST_TRACE=1`). Plaintext reports on the `rtcp1` data channel and the audio track's SRTCP are read in full; encrypted video SRTCP is only counted from its clear header, and a header, or a report with no NTP time (`ntp_us` null, never 0), anchors no clock. Not yet checked on the TV.

The same capture lists, for each video picture of its first 12 s, the sender's prefix fields (`frame_prefix` in `<nonce>-streamer.json`, at most 2048 rows): the 32-bit capture time, the `0x200` sender-paced flag, the `0x201` presentation time, the `0x202` access-unit length, any other tag, and the prefix's declared length against what the receiver strips. A field the sender did not send is null, never 0. The parsing follows OpenNOW main (`a9de957a5902`, `assembled_video_payload`), which documents no field, so each meaning is an inference; the one prefix inspected from the TV held only the capture time and `0x202`. `game/vrr-probe/analyse_capture.py` reports the capture-interval distribution, the paced-flag share and the capture-time drift against RTP time, apart from the sender-report outcomes. A capture time or a paced flag alone does not show changed pixels, accepted Cloud G-SYNC (the `NVST cloud-gsync` line's `finalized cloudGsync` does) or a panel scan. Capture off costs one atomic load per picture; the stream is unchanged. Not yet checked on the TV.

Home's moving wallpaper steps at its set rate on the 120 Hz panel. The UI engine counted the wallpaper's steps in 60 Hz refreshes whatever the panel ran at, so at 60 fps on the 120 Hz panel it asked for a frame at every refresh (119.9 flips a second on the set, against 60.2 with the wallpaper still), and a step could come up to 25 ms early. The compositor now tells the engine the panel's refresh at every tick; at 120 Hz a glass pane that stops gets its refraction back after 50 ms instead of 100. `ctl merge on|off` switches a step's move into a frame drawn for something else without a restart, and `ctl status` gains `ui`: the refresh the engine counts in, the wallpaper's steps and those moved, and the flips by what their frames were drawn for. Not yet checked on the TV.

LG's power-off warnings (sleep timer, power-off timer, Auto Power Off) are drawn as "Sleep timer", "Power-off timer" and "Auto power off" with a short sentence ("The TV turns off in 1 minute.") and LG's own buttons, actions and timeouts. The services send them with no title, which showed their service name (`com.webos.service.tvReservationAgent`, `com.webos.service.nop`) as the title and left `<br>` markup in the message; an alert's markup is now stripped and a missing or id-like title never shown. Not yet checked on the TV.

Dolby Vision plays in LG's Cinema for a dark room or a bright one, picked by the helper from the TV's light sensor and, when the light is in between, the time of day. The choice is made as a video starts and changes during it only for a lasting change of the room's light, at most once every 15 minutes; a mode picked by hand, or a session that starts in Game or Personalized, is left alone until the next video. Settings › Picture › Dolby Vision room mode switches it off. The two Cinema modes of HDR and Dolby Vision read Cinema · Dark room and Cinema · Bright room. Not yet checked on the TV.

Settings › Home › Profile button puts the profile pill at the left end of the top bar, with the search, camera, bell and gear buttons at the right end (`layout.statusBar.profile`: `left` or `right`, kept for the active profile only; Right is unchanged).

Settings › Sound › Digital sound output keeps Passthrough. LG keeps that setting per audio input, and the page wrote it under the Sound category's whole dimension (audio output, input and sound output), which SettingsService rejects with `SET_MERGE_FAIL` and reads back as Auto. A setting is now written under its own dimension only, and Digital sound output is written for every audio input, so it holds across inputs and apps. Not yet checked on the TV across standby and reboot.

The receiver page holds still. The helper took Audyssey's `control="2"` for unavailable and gated sound mode, LFE, compression and loudness on a decoded signal that a Dolby Digital surround programme from Live TV does not report (`SYSDA Unknown`), so those rows went off; it now reads what is usable from the receiver's own `GetAudyssey`, `GetSurroundParameter` and `GetSoundMode` answers. Values no longer expire between the helper's read rounds (about 6.5 s, past the page's 6 s limit) or vanish on a mode or signal change: a change only holds the controls that depend on it until they are read again. A change shows at once with "Applying…" under its own row, others made meanwhile wait in line (the latest per setting), and every row keeps its size and place, disabled with its reason rather than removed. While the receiver does not answer, the page keeps its last values and the status chip says so. Not yet checked on the TV.

The Home weather card's rain, drizzle, storm and snow now fall across the whole top of the card, edge to edge, with feathered edges at the sides, the top and toward the hourly row, instead of in a box under the cloud; the left side stays faint behind the temperature. Not yet checked on the TV.

Auto brightness starts and no longer pauses on Home. It read the picture's dynamic range from a settings answer that never carries one and took the empty value for HDR, so on Home and in SDR apps it showed "Paused for HDR" and wrote nothing (HDR and Dolby Vision still pause it); the range now comes from the picture module, which hears it from LG. It also reads the sensor and takes over in the first pass after the switch, the screen or the sensor comes back, where it waited out the idle sample timer and, after a pause, the 10 s look. LumaTV no longer shows LG's Energy saving row in Quick Settings or Settings › Picture (nor its Minimum Brightness row): auto brightness is the one brightness control, and while it is on it holds LG's Energy saving off and puts the saved value back when it stops, as before; LG's own menus are untouched.

GeForce NOW sessions now ask as NVIDIA's own TV client does: `internalTitle` is null and `accountLinked` is true only for a store that signs in through GeForce NOW with a connected, unexpired link (never for Steam), so an owned Steam game starts by itself instead of stopping in Steam Big Picture. The in-stream menu gains a Steam overlay item for Steam games (the engine's `steam-overlay` feature and `streamer.control` action, patched into opennow-core), which types Shift+Tab into the game; the official client's Guide button never reaches the host. The old GFN shell no longer sends `accountLinked`. Not yet checked on the TV: the game starting by itself, the in-game HDR option no longer greyed out, and Shift+Tab opening Steam's overlay.

The in-stream menu's Steam overlay now opens on every press. The streamer typed Shift+Tab as four key events in the same instant, which Steam's once-per-frame hotkey check saw only now and then; it now holds Shift, then Tab, for 160 ms in all and ignores a second press until the first finishes. On a controller, X opens it from any item of the menu and the item shows X in the active Button labels style (Xbox, PlayStation, GameSir, Leadjoy). Diagnostics log a `steam_overlay` event with `sent`, `refused` or `no_session`. Not yet checked on the TV.

GeForce NOW paces its video for the panel. With DLSS frame generation the server sends frames in pairs, about 4.5 ms apart and then a long gap, while the network adds under 0.3 ms of jitter; the TV's player shows each frame as it arrives, so 100+ fps judders. The streamer now hands video frames to the decoder at the stream's measured frame period, holding a bunched frame for at most 1.5 frame times (12.5 ms at 120 fps) and starting afresh at a keyframe, a recovery or a stall; frames that arrive evenly go straight through. Settings › Streaming › Frame pacing chooses Smooth (the default) or Lowest latency, which hands each frame over as it arrives. The stats overlay's Stream section shows the pacing delay and the host's frame spacing (from RTP timestamps) next to the arrival spacing, and Frame timing names an uneven feed as the host's, the network's or the TV's. The ANNOUNCE also sends what the official client sends from a TV: at 120 fps a fixed 120 fps encode with its capture and decode-time thresholds, frame-rate control above 60 fps with a 100 fps floor at 120, the server's own choice of per-frame RTP timestamps, `dx9EnableHdr` always, and a QP floor of 14 for 10-bit HEVC; SDR HEVC now streams 10-bit. Not yet checked on the TV.

The Home dock's Apps button is a frosted-glass tile with a 3 by 3 dot grid in the theme's accent, following theme changes live, instead of LG's green store icon. LG's Content Store is no longer a tile in All apps, the categories, the dock's candidates or the installed count; it is the last row of the Apps screen's rail, with a store glyph, and opens LG's store (the row says so when the TV has none). The `grip` and `store` Lucide glyphs are added to the vector source. Not yet checked on the TV.

The compositor makes its page flips on a commit thread of its own, SCHED_FIFO one above the frame loop (21 by default), instead of leaving them to the kernel's time-shared commit worker. The thread's commit blocks until the frame's GPU fence has signalled and the flip is on the screen, so the flip is programmed at that thread's priority the moment the fence signals; the two Settings drops of the 2026-11-21 120 Hz gate were frames done 0.8 and 1.9 ms early whose worker got no CPU in time. Every atomic commit, the test-only commit of a buffer for direct scan-out included, runs there, so the loop never waits behind the display's locks; a buffer that would have to wait for a flip to be tested is composed for that frame and tested at the next. The thread ends before the output lets go of the display. Not yet checked on the TV.

The compositor's ring names two causes of a 120 Hz refresh missed that it could not tell apart before. A flip that skipped a refresh with its frame's GPU work already done adds `gpu done X ms before the refresh it missed`: the kernel's commit runs on a time-shared kernel worker after the in-fence, and in the 120 Hz gate of 2026-11-21 both Settings drops were frames finished 0.8 and 1.9 ms early whose worker got no CPU in time, held off once by the loop taking in a UI commit and once by the UI at nice -19. A frame that changes nothing but is drawn and flipped with no flip in flight writes a `K` line with the reason it was not kept; the quick panel's drop in the same gate followed such a frame at the gear tap, flagged as a motion's.

Settings' rail names the picture preset in force (LumaTV Vivid, not the LG mode under it), the Mode cards show fewer at a time so every preset's name fits whole, and a Quick Settings list long enough to scroll keeps its whole explanation. Not yet checked on the TV.

More of the shell takes its colours from the active theme and follows a theme change live: a dock tile whose app names no plate colour wears the theme's sheet with its raised edge, and the dock's focus glow falls back to the theme's accent; a context menu's raised tile uses the theme's tile radius; a focused smart-home item is the theme's raised glass, edge, lip, sheen and shadow; the letter on a profile colour is whichever of the theme's two inks reads better; the During the screensaver picture, the camera grid's veil, the full camera view's veil and the camera options' switch use the theme's roles. An app's own plate colour and a profile's chosen colour stay as given, since they carry meaning. Not yet checked on the TV.

Weather from a Home Assistant entity can come from the LumaShow integration's `weather` module, with no Home Assistant link or token on the TV. The On Home listener offers the module; while the integration sends it (*Send a weather entity to the device*), the helper chooses the Settings entity there and maps its snapshot, otherwise it reads the entity over the saved link as before. Both ways go through one mapping: a read over the link is first put in the module's snapshot shape. The sunrise, sunset and radar centre need the integration's `home`, sent from lumashow-ha's next release. Not yet checked on the TV.

Play on a held camera picture plays on from that picture, with no black gap. The full view dropped its hole over the video while the recording was dialled, so the screen went black, and the helper dialled from the key picture the held one was decoded from, which on Backyard (about 4 s between key pictures, 2026-11-21) began 4 s before the held picture. The helper now dials 500 ms before the held picture and feeds the decoder on from that picture's twin in the new stream without a flush; a stream without it is flushed at its first key picture of another run, as before. The view stays paused, with the held picture shown, until the new stream's first picture. It needs the Scrypted bridge 0.2.10, which copies a recording that its recorder describes by codec alone (Backyard's H.265 at 0 x 0) instead of encoding it after a bridge restart; that encode ran below real time, fell behind and failed the recording. Not yet checked on the TV.

A camera recording that runs out before its window ends hands over to live at once. The helper said the recording had ended only after the bridge answered its stop, and the bridge answers once its ffmpeg is gone, which can take its whole 2 s kill grace: on the TV (2026-11-07) a recording that ran dry reached the full view 2.0 s after its end was seen. The stop now goes out alongside the end. Not yet checked on the TV.

A camera Scrypted marks offline is no longer passed over: the camera list and the helper's pop-up pictures and stream reads ask for it as for any other, since the mark can be wrong (Plant Room was marked offline while its stream opened in 38 ms), and the grid and the list say "Offline" only while no fresh picture arrives. It needs the Scrypted bridge's matching change, which tries such a camera instead of refusing it. Not yet checked on the TV.

The Magic Remote's pointer follows the remote again after arrow keys hid it and the wheel brought it back. The compositor told lginput2 "hidden", which left the remote awake with its position feed gated until it next slept; it now says "standby" as LG's compositor does, so the next wheel turn or movement wakes the remote and positions flow. A pointer brought back this way appears at the screen centre, where lginput2 restarts its positions.

Auto brightness: OLED pixel brightness follows the room's light from the TV's own light sensor, between half the picture mode's level in the dark and the level itself in a lit room, and never above it. It replaces LG's Energy saving Auto, which is switched off while it runs and put back exactly when it stops. The room must stay brighter for 10 seconds or darker for 30 before anything moves, and the panel then changes one step at a time, at most 0.4% a second down and 0.8% up; a lamp switched on or off (a change of at least double and 4 lux that holds for two readings up or three down) is followed by a faster eased ramp of a few seconds, never a jump, and switching it on ramps from the picture's value; a video starting takes its new level with the mode change. Moving OLED pixel brightness while it is on sets the level wanted in that light, as on a phone. It holds still in HDR, Dolby Vision, games and while Home dims the screen. The switch is Settings › Picture › Auto brightness and a Quick Settings tile beside OLED pixel brightness, off by default. It only lowers light output and adds nothing on screen. Not yet checked on the TV.

Settings, the quick panel and every hint row do less drawing on the UI thread, with the same pixels. A hint's key and action glyphs are drawn once for each size and colour and kept, where every change of hints drew them again (30–280 µs a glyph on the host, about 0.95 ms for each Settings bar update). Icons are scaled once for each size and then only tinted for each ink, so the rail's icon in the chosen row's ink is a tint, and the scaling works out each source column's and row's share once instead of for every pixel, about twice as fast.

LumaTV can replace LG's memory manager (memchute) with its own, off until `lumatv mm on`: launches get room by closing background apps oldest first (third-party before LG's, never Home, LumaTV's or LG's kept apps), with the levels, signals and preload gate LG's callers expect. Whenever LumaTV's side stops, LG's memory manager takes over within seconds and the phone is told; three failures in ten minutes leave LG's in charge until the next boot. Not yet checked on the TV.

LumaTV and the apps' menus keep one picture mode and SDR video another: a video playing full screen in an app for 2 seconds switches to the video mode (Filmmaker, the mode in force on the first run), and 3 seconds without one switches back to LumaTV's mode. HDR, Dolby Vision, HDMI inputs, Live TV and games keep LG's own picture, and a mode picked while either is in force becomes its new choice. Settings › Picture and Quick Settings list three presets after LG's modes: RTINGS Accurate and RTINGS Richer Color (RTINGS' C4 settings without the peak brightness boost) and LumaTV Vivid, the default for LumaTV, which takes its pop from the panel's native gamut, more colour, gamma 2.2 and a slightly cooler white at the owner's Filmmaker light output (OLED pixel brightness 75, Energy saving Auto). Each value a preset replaces is kept and can be restored; white balance and colour management are never written. Settings › Picture › Separate picture for LumaTV and videos turns it off.

The screensaver no longer puts the TV in standby while an app holds an audio decoder or a sound output (music with a still screen, an AirPlay or Spotify stream): the saver stays up, and the `screensaver.standbyHours` countdown starts again from when the sound stops. The media server is asked every 30 s while the saver is up; an answer that does not come leaves the countdown as it was.

The helper gives the app on screen first claim on the TV after Android's process states. Apps behind it get an `oom_score_adj` of 900 for the one that left last, rising by 10 per older app to 999, share the CPU at Android's background weight (52 against 1024), have their memory soft limit set to 0 and are frozen 10 seconds after leaving the screen; an app coming back gets every value back at once. Under memory pressure the oldest frozen app's memory is reclaimed first, and at lmkd's low-RAM thresholds the oldest background app is closed through LG's app manager with a toast naming it, one at a time and at most three a minute. LG's apps, LumaTV's apps, apps on screen or playing audio and the apps LG's memory manager keeps are never frozen or closed. Every change is journalled and put back at the helper's stop and its next start; `appPriority.enabled` in `helper.json` turns it off for diagnosis. Not yet checked on the TV.

Game mode gives a native game (LumaGame, GeForce NOW, Punktfunk) as much of the TV's memory as can be spared while it is on screen: background apps that are not LG's, LumaTV's, kept by LG's memory manager or playing audio are closed with a toast naming them, Home's weather and news and the guide's downloads pause, and the remaining apps' memory is reclaimed, memory compacted and the clean page cache dropped once. It ends 5 seconds after the game leaves the screen, and going back to Home can take a moment longer. The switch is Settings › System › Game mode, on by default; other apps ask for it through `POST /v1/gamemode`. Each game-mode step reports what it did itself and never the change of `MemAvailable`, which the game moves as well (a step read -45 MB on 2026-11-21 under GeForce NOW): closing counts the anonymous memory of the apps that exited, reclaim the charge its memory groups released, dropping caches the page cache and reclaimable slab released (`cacheMb`), and compaction, which frees nothing, the free memory gained in blocks of 64 KiB or more (`contiguousMb`); none is negative, and `memAvailableMb` gives the system's figure before the first step and after the last. Not yet checked on the TV.

The feeder's NDL player no longer answers render-queue and audio-buffer queries once its load is released, as the starfish player already did, so nothing polls a released pipeline after the final unload. Host-tested only; the recorded `g_object_get` warnings were one per second of video-only playback, not after an unload, and the silent audio plane loaded since `bc3ba85f` already stops those.

The helper's memory no longer grows with its event ring. The ring of the last 256 hub events kept each value as a parsed JSON tree, about eight times its text, and On Home published its whole 24 KB status every 10 s for an `at` stamp nothing reads: on the TV the ring held 24.5 MB of the helper's 44 MB of private memory. Events now keep compact JSON text, which `/v1/events` writes out byte for byte as before, and On Home's stamp alone raises no event. The guide's per-channel programme lists no longer keep room for the programmes the merge left out (23,300 places for 14,700 programmes on the TV). On a host replay of the TV's mix under musl, the hub's resident memory fell from 32.8 MB to 5.8 MB. Not yet measured on the TV.

A stream is held to what the TV's network port can carry: the link speed of the interface that has the default route is read every 3 seconds, and every engine (GeForce NOW, Punktfunk, Sunshine and Apollo) is asked for at most 85% of a wired port's speed, so this TV's 100 Mb/s port limits a stream to 85 Mb/s. Settings › Streaming says so under the Bitrate row and the saved choice is kept, so a faster port lifts the limit by itself. On Wi-Fi the link speed says little about what the TV can carry, so the row only says that no limit is applied. OpenNOW's transport on Linux now survives a failed UDP send, as OpenNOW #1239 does on Windows: a send that fails with EPERM, ENOMEM, EADDRNOTAVAIL, ENETDOWN, ENETUNREACH, ENOBUFS, EHOSTDOWN or EHOSTUNREACH drops that one datagram, and the stream ends only when failures at one send site have lasted as long as the stream's media timeout (8 s for GeForce NOW). Punktfunk's count of packets the TV's own network stack dropped, and its dropped frames, show in the Stats overlay ("Dropped by the TV", "Frames dropped") and in the diagnostics `stream` and `frame_trouble` lines, and the engine's log (INFO and above, with a receive-counter line every 10 seconds) now goes to the feeder log, as the GeForce NOW engine's does.

GeForce NOW keeps its stream while the in-stream menu is up. The menu paused OpenNOW's video receivers, which then skipped SRTP for every packet; once more than 2^15 packets had gone by unseen (during a 72 s menu on 2026-11-20), every later packet failed authentication and the session ended as a lost connection. The menu now takes only the controller and the stream keeps running under it. OpenNOW's transport and core crates are now copies of the pinned revision, each with a VENDORED.md listing what it carries. The transport retries a packet that fails authentication up to three SRTP rollovers ahead, so a long network outage no longer leaves every later packet failing; a session that gives up while packets arrive but fail authentication now says so instead of reporting a timeout; and a stall in produced frames asks for a keyframe after 1 s instead of 8 s. From upstream OpenNOW: FEC gap waits run side by side (#1450), the encoded media queue holds 32 frames instead of 8 (#1451), and ANNOUNCE returns the server's split-encode setting (9d2e0fb), which upstream measured taking 3840x2160@120 from about 96 to 120 fps. Core's own tests are not run in this workspace. Not yet seen on the TV.

OK on Live TV raises LumaTV's own channel banner instead of LG's: the channel's number, name or logo, the programme with its start and end and how much is left, and Guide and Details buttons, in the theme's glass, for eight seconds or until Back. Guide opens LumaTV's guide. The Guide and List keys open it as well, so LG's guide is no longer started for them. OK stays Live TV's while an emergency alert shows.

The number keys on Live TV open LumaTV's own channel entry instead of LG's: the number typed and up to four matching channels with what is on, in the channel banner's strip. It tunes 2.5 seconds after the last digit (1.5 seconds when one channel matches) or on OK, and LumaTV's channel banner follows. Up and Down pick another match, Back and Left take a character away and close it when none is left, and any other key closes it. The dash key, and Guide while a number is being typed, enter the sub-channel dash; the dash key at rest opens LumaTV's guide. Unlike LG's, a number without a dash also matches the sub-channel it spells, so "52" lists 52 first and then 5-2. Only tuner channels are listed. LG's entry is used while the shell is not running, during an emergency alert and over LG's pop-ups.

With LG Channels switched off, Live TV no longer asks "LG Channels is now available. Do you want to set LG Channels now?". Live TV asks whenever the switch is off and it has no answer on record for the TV's country, and its two-minute timeout records none; switching LG Channels off now records the answer its No button records, also at each helper start while the switch is off.

Settings › Sound › Receiver carries the AVR-S760H's own controls: the Movie, Music, Game and Pure buttons and its twelve sound modes, Quick Select 1–4 (also when no memory is active), subwoofer and per-speaker levels in 0.5 dB steps, LFE, dynamic compression, loudness management, Dialog Control, subwoofer in Direct and Stereo and Zone 2 mute, beside the existing tone, Dialog Enhancer, Audyssey, ECO and Zone 2 controls. Each is writable only when the receiver's mode and signal allow it and is confirmed by the receiver's read-back. The reported mode (`DOLBY AUDIO-DD+DSUR` and the like) is now recognised, and a sound mode write waits past the receiver's repeat of the mode being left. Other identified Denon models get power, input, Stereo and Direct; controls a model lacks are left off the page. Not yet seen on the TV or receiver.

Over an app the mute mark keeps to the top right corner, under the format badge and below the row where apps keep their buttons, instead of hopping between the top corners, where it covered app titles and menus; the foot of the screen is where players draw seek bars and times. It steps between four places of a small square there so the panel never holds it still, and moves to the top left while a panel, the camera pop-up or a card is over those places. A mark the owner placed in the layout editor is unchanged.

LumaGame keeps remote diagnostics on across installs. webOS's installer resets the app's data files to 0777, and LumaGame ignored a diagnostics file others could read, so each install silently turned diagnostics off; it now makes its own file private again and keeps the settings.

Installs check that video still reaches the panel. `cutover.sh enable` and `disable` end by playing a short silent clip through LG's decoder for the app in front and reading the scaler, the display window and a VIDEO capture; when no picture comes out they exit 12 and say the set needs a reboot, the only recovery known for the black video of 2026-11-17. `lumatv video-check` runs the same check after an app install. The check is skipped with the panel off and never wakes the set. Seen passing on the TV under both compositors; the failure branch is covered by host tests only.

The format badge shows the sound of apps that decode it themselves. An app (Marquee, a native Plex client) posts what it delivers to the helper's `POST /v1/media/audio` (codec, Atmos, channels, repeated every 30 s; the entry ends 75 s after the last post) and the badge puts the matching mark (Atmos, Dolby TrueHD, Dolby Digital Plus, Dolby Digital, DTS:X, DTS-HD, DTS, PCM) and the 5.1 or 7.1 mark beside the size and range, while that app is in front and the entry is for the picture shown. The marks stay on one row: past half the zone's width the speakers go first, then a Dolby Digital family sound takes the Dolby Audio mark. See `docs/media-audio.md`. Not yet seen on the TV.

LumaGame hints show the controller's A, B and Y when a controller was the last input used (or is connected and the remote has not been touched), and the remote's icons again after a remote key. A selects, B is Back, Cancel and Keep, Y is Sort in the library and Stats in the stream menu. Y on the controller never released its Menu key, so it did nothing and swallowed the next A press; it now releases. Not yet seen on the TV.

After a stream ends, LumaGame no longer turns black with no way out. Settings opened from the in-stream menu left that menu on the Back history, so Back on the game's page reopened it for the finished session and its Resume led to the empty stream page, which neither keys nor a relaunch left. Back now takes the menu off the history, the session's end clears it, and the stream page or menu shown without a live stream falls back to the game's page. Not yet seen on the TV.

LumaGame has a new icon: a game controller knocked out of a bright foam-to-iris plate. It fills the Home tile edge to edge; the old icon had transparent corners, so Home drew it inset and small. Not yet seen on the TV.

A GeForce NOW session asked for in HDR now carries the default display data (1000 nits peak, 400 nits frame average, 0 minimum) that other clients send, in LumaGame and in the older GeForce NOW app; both had sent a peak/minimum pair without the frame average. Whether Doom Eternal's own HDR switch then works is not yet checked on the TV.

GeForce NOW sessions in 10-bit, which every HDR session is, no longer end before their first frame. The stream setup announced the chroma format as 1 for 4:2:0 and 3 for 4:4:4, the codec's own numbering; the service reads the field as a 4:4:4 flag (0 or 1), and OpenNOW's field logs show no 10-bit session reaching video with the old values (#1265). The setup now sends 0 for 4:2:0 and 1 for 4:4:4, in 8-bit sessions too. Needs a rebuilt streamer, not the core. Not yet seen on the TV; an SDR session must still start. Whether the service then accepts HDR is a separate question: the `hdr_missing` event in the remote diagnostics says which side dropped it.

The launch screen no longer overlaps its text at large text sizes, and has a progress bar that fills only as the GeForce NOW queue position falls and otherwise sweeps (not drawn with reduced motion). Cancel is now a button the controller can focus. Not yet seen on the TV.

A GeForce NOW game quit from inside it (its own Exit to desktop) no longer leaves a black screen and a session LumaGame still thinks is live. The core keeps a stream's end only as a status it reports when asked, so the streamer now forwards it to the engine over the pad side socket; LumaGame returns to the game's page with "The game ended.", or "The connection to GeForce NOW was lost." once the stream's own recovery gives up, and a stall the stream rides out ends nothing. Punktfunk and Sunshine/Apollo games that end on the host show the same notice. Needs a rebuilt streamer and engine, not the core. Not yet seen on the TV.

LumaGame's menus scroll smoothly. Home's rows, the Library grid and Settings pages moved on a 150 ms timed curve that restarted from rest, at the curve's opening speed, at every key press, so a held key stepped; they now glide on the theme's critically damped spring (`motion.scrollMs`, 260 ms), which a new press continues at the speed the page already has. A Settings, Hub or controller page scrolls as one group instead of each row easing on its own, and the Integrations list scrolls with the focus instead of redrawing a window of rows. Reduced motion still moves at once.

With the Liquid card glass, a D-pad move leans the focusable it lands on a few pixels the way the focus went; it springs back on the focus spring and settles before the lift, which is unchanged. The lean is 3 px at full glass strength (at most a fortieth of the focusable's shorter side) and is off for the other glass styles and under reduced motion. The one it left does not lean.

The Liquid card glass splits colour at its bent edge like a prism, and its edge line takes on the hue and brightness of what lies behind it. Both cost two extra backdrop reads and a few instructions in the bevel only; other glass styles are unchanged. Not yet measured on the TV.

LumaGame's Leadjoy settings add keyboard and mouse action mappings, reported stick options, paged motion trigger keys and Sub1/Sub2 activation. Unknown fields are retained; model-dependent curve points and centre offsets stay read-only until the exact model is identifiable. Real-controller behaviour remains untested.

Picture-only Starfish and ES streams no longer query an audio buffer they did not load.

LumaGame marks a disconnected engine's targets offline while keeping its library and remembered choices, until the engine reports fresh target status.

The PC streaming engine can request 5.1 Opus or stereo (the default). Feeder protocol 2 carries the negotiated channel mapping without changing stereo or camera loads; 5.1 uses NDL only. Receiver output and speaker routing remain untested on the TV.

Smooth transitions freeze an eligible app and its grouped UI in bounded GPU-only memory for the trip to Home and back. The saved picture stays until fresh app content reaches the display, with a bounded fallback that leaves navigation working; video-plane apps fade without zooming. Motion remains off by default pending TV acceptance.

Dormant video exports do not block eligible RGB menu snapshots. An actual video hole, including paused video, still discards the saved picture and keeps video stationary.

LumaGame has opt-in remote diagnostics in Settings, with a private write token and no default destination. It sends bounded batches of lifecycle, draw/swap and aggregate stream measurements; switching it off discards unsent events. An already delivered message cannot be recalled.

LumaGame's remote diagnostics has a log level in Settings › Diagnostics: Error, Warn, Info (the default, and what settings saved before it keep), Debug and Trace. Warn adds stalls, packet loss, missing HDR, engine errors and a stream whose video window is still muted or empty five seconds after it ran; Info adds the session's phases, negotiated stream format, the TV's display mode with the video window's mute state, and the time to the first picture; Debug adds two-second frame pacing; Trace adds six-second timing histograms and the Lab's round-trip times. A busy stream is estimated at 2 KB a minute at Warn, 23 KB at Info, 29 KB at Debug and 31 KB at Trace, within the unchanged 3 KB batch every five seconds, where Trace and Debug lines yield first. The sizes are estimated from a synthetic stream; none of this has run on the TV.

LumaGame (`org.nphil.lumagame`) is a game streaming app of its own that puts GeForce NOW, Punktfunk and Sunshine/Apollo (the separately licensed GameStream engine, pinned at 0.1.1) behind one library on the video plane. Its engines take the app's common stream settings: resolution, frame rate, codec, HDR and bitrate (5–150 Mbps), with AV1 up to 60 fps. LumaTV's package carries it once built; `lumatv game install` puts it on the TV beside the GeForce NOW app, and `lumatv game adopt-gfn` copies that app's sign-in so GeForce NOW needs no new one. A Gaming plugin (off by default) gives a session's controller readers real-time priority; its low-latency picture controls stay unavailable until qualified on the TV. Not yet accepted on the TV.

LumaGame's This TV integration lists the installed apps again on a TV with many: the feeder sent the application manager's whole reply to the UI and refused it over 128 KiB ("the installed app list exceeds the lifecycle limit"), so it now sends each app's id, title and icon, which is all the UI reads. An integration's error also no longer turns up as a notice on pages that are not about it, such as the controller lab; it stays on the integration's own card, and a notice no longer follows its page to another one.

This TV updates the library immediately when an installed app is selected or the installed app list is refreshed. Selected apps lead the refreshed list without changing focus or moving rows as they are toggled.

From LumaGame's first run on the TV: the menu's controller grab, once given up, is no longer taken back from the game stream; the controller's Guide button opens the in-stream overlay in GeForce NOW and the overlay reads the controller; pairing with no PC found offers another search or an address after 20 s; ending a cloud session names the service rather than a PC; play time under an hour reads in minutes; an unchecked game on a linked, online PC or service reads Available; the Integrations list has one heading per kind. The app's data directory is made on the first launch without closing the shared data base to other apps, and `lumatv game adopt-gfn` leaves `engines/` to the app. The GeForce NOW engine no longer sends its core an unknown shutdown call. LumaGame keeps its linked shader programs between starts (1.3 s of linking on the set's Mali). The Gaming plugin's controller boost needs a helper from 099f6ab3 or later.

From its second run: the controller reaches the game stream, because letting go of a controller grab now releases it (the release went to the kernel as a pointer, which it reads as a second grab, so the menu kept the pad through every stream); with no PC found, Try again has its label and Enter address opens the address entry instead of a "Link cancelled." notice; the featured game's play time reads in minutes.

LumaGame's Settings › Controllers has a controller lab, which shows each pad's inputs, times its reports, finds stick drift, sets the engines' stick shaping, rumbles the pad and lights the screen on a press for a phone-video latency check. Pages for the GameSir Cyclone 2 and the Leadjoy Xeno change the controllers' own settings through the Gaming plugin's helper and read every change back. The Leadjoy page covers lighting, controller mode, polling, profiles, button, stick-direction and motion-gesture mapping, macros (assigned to buttons, edited step by step, created and deleted), sticks, triggers, motion and rumble. Neither page has changed a real controller yet.

Game stats is a Gaming-owned plugin stepper using LumaShow's shared tile contract (`30dc185447`). Off, Compact and Full share LumaGame's overlay setting; unavailable or disabled plugins cannot dispatch choices.

The game stats overlay shows a GeForce NOW stream's numbers: the engine read the core's reply at the wrong level and the core announces the streamer only as it starts and stops, so Frame rate, Stream and Controller read "No data" during a game. The streamer now forwards each telemetry second (frame rate, bitrate, the transport's ping, interarrival jitter, packet loss) to the engine over the pad side socket, and the engine reads the core's `streamer.changed` status at the right level. The ping is a measured round trip; decode and host time stay blank because the streamer reports none. Needs a rebuilt streamer and engine, not the core.

LumaGame's focused controls zoom by the theme's scale instead of showing an underline, and keep the zoom, applied at once, when Reduce motion is on. Persistent selections retain their own markers. Home rows and the Library grid scroll as clipped groups, keeping adjacent tiles ready so they move together instead of popping into place; covers whose art arrives late fade in.

A Home Assistant gateway plugin (Settings › System › Home Assistant gateway, off by default) answers Home Assistant's LG webOS TV integration on port 3001 with a gateway written in Rust (`ssgw`) in place of LG's; Home Assistant keeps its pairing. Every connection the Rust gateway does not take goes to LG's gateway, so a crashed or missing gateway costs Home Assistant a reconnect, not the integration. Each crash is kept on the TV with the gateway's last 300 log lines, shown on the page until it is marked read, and sent once to a Home Assistant notify service set on the page. After three crashes within 10 minutes the plugin leaves the port to LG's gateway until the next boot or Try again. `lumatv ssgw off` gives the port back to LG's gateway and switches the plugin off; the escape's stock-UI restoration and `cutover.sh revert` run it.

With LG's extras off, declutter's boot hook restarts LG's shared JavaScript host when it still holds one of the six services after its first pass or after its last: LG starts them as their activities fire, before the hook has cancelled them all.

Nothing is drawn while the screen is off. Home's moving Silk wallpaper kept stepping through standby, so the compositor drew ten full 1920x1080 frames a second for a dark panel (7 % of a core and 10 % of the GPU); it now stands still while the screen is off. With the screen off Home also no longer wakes the UI once a second for its clock, sends its profile picker's unchanged poses again, or reads the theme and layout files every 2 s; the wake draws Home for the time it is and reads the files at once. The mute mark, which moves every 10 s so the panel never holds it, also waits for the wake. A compositor started with the TV already in standby (an install, a restart, a boot into standby) gets no power-off round from tvpower, so it took the screen for on until the next wake; it now takes the first power report's standby (`ACTIVE`/`always ready` on the set) for the screen off.

A Beszel plugin (Settings › System › Beszel, off by default) makes the TV a system of a Beszel hub. The helper runs Beszel's own agent (0.21.1, linux arm64, shipped in the package) only while the plugin is on, with the hub address, key and token from the hub's Add System; the token is kept on the TV. The hub shows the TV's CPU, memory, swap, storage (Apps and Data), Ethernet and Wi-Fi, the SoC temperature and the Mali GPU's load and memory, which the helper reads as root and hands to the agent. The agent used 0.03% of one core and 11-13 MB of memory on the TV.

The Beszel plugin runs a built-in agent written in Rust (`beszel-native`), which sends the hub the same data as Beszel's own. Against a 0.21.2 hub on a PC, over 180 s of the hub's live view, it used 0.14 s of CPU and 2.2 MB of memory, against 0.41 s and 13.2 MB for Beszel's agent. When a hub's protocol moves past it, the helper runs Beszel's agent, which still ships in the package, until the plugin is switched off and on again.

A tuner channel change shows the new channel's picture about 0.5 s sooner: 1.35 s from the request on average over 60 changes between two frequencies, from 1.86 s. The pipeline a stream lets go of stays playing for 1 s and the next tune plays its channel on it, instead of closing it and opening another (0.13-0.17 s); the lock is checked every 10 ms instead of 100 ms; and a channel streamed before is routed with its last PIDs as soon as the tuner locks, so its first whole picture gathers while the tables are read (the wait after the tables fell from 0.76 to 0.33 s on average).

The native Home stub no longer covers an app opened just after SAM restarted it. SAM's launch event for the restarted stub can be handled after the new card has mapped and the app has been raised over it (HDMI 2, 0.35 s after SAM's event on the set), and it raised Home over the app. An event that finds the stub's card under 2 s old and under an app now raises nothing and is journalled; SAM sends none for a stub under about 3 s old, so a launch of Home over an app is unchanged.

On an HDMI input LG's own input pill no longer shows beside LumaTV's. LG draws it into the input's own window about 0.6 s after the switch, and only Live TV's window was blanked for the stand-in banner; the pill's place is now blanked on whichever input is in front, where LG's banner setting puts it, for the first 6.5 s, and given back when the input leaves, the screen sleeps or the owner's banners go off. Live TV's claim, with its Guide chip and channel keys, is unchanged.

An optional `lumatv sysbus` repair gives LG’s shared JavaScript service host a private Luna binding that forwards dead-connection errors and keeps timer units in milliseconds. Only the known webOS 10.2.1 files are accepted; `off` restores the original launcher. A compositor `disable` (install and test cutovers) no longer switches the repair off; only the escape's stock-UI restoration and `cutover.sh revert` do.

`lumatv lgextras off` cancels the activities that start six services in LG’s shared JavaScript host (the Home Dashboard agent, store billing, the Gallery+ and Quick card previews, Sports Alert and Magic Number), and declutter’s boot hook cancels them again after every boot; `on` creates them again from LG’s files and `status` lists each activity. Installs and cutovers leave the choice as set. `docs/research/jshost/watch.py` records when the host starts, what started it and how long it stays.

Settings now controls LG Channels and its background preload, while preserving the original preload policy when re-enabled.

Home Assistant weather now calculates sunrise and sunset for each forecast day from the coordinates of the Home Assistant home. The UV index shows the current value when available and, when only a daily peak is supplied, labels it as the day's peak. Cloud cover has its own row under the humidity gauge.

With Full width on, the status bar's free side shows what the bell holds unread: a glyph for each source with unread notifications (a count when it has more than one, at most six and then "+N") and a line with the newest unread title, which gives way to the next every 6 s by a crossfade. OK on a glyph or the line opens the notifications panel on that source's group. Nothing unread leaves the glass empty. A Notification ticker switch beside Full width in the layout editor turns the line off and keeps the glyphs; it is on by default and saved with the status bar's placement. The editor's buttons wrap onto a second row when they do not fit at large text sizes.

An idle Home dims after 3 minutes and the screensaver comes after 5; LG's idle timer brought the saver at 3 minutes, before Home's own dim at 5. Each wait is a Settings row, 1 minute to 3 hours or Off: Dim the screen after (System › OLED care › LumaTV panel care) and Screensaver after (Home & look › Screensaver), which replaces LG's Screen Saver Standby Time (3 to 30 minutes only). The compositor runs LG's screen-saver timer at LumaTV's wait and writes nothing of LG's. A dim set at or after the screensaver does not happen first. The TV's auto power off timers are unchanged.

A camera pop-up no longer holds the screensaver back. LG's screen manager was told each pop-up was a full-screen video and restarted its idle timer for it, so with pop-ups arriving the saver never came; a pop-up is now reported as the window it is, and only a key or pointer movement restarts the wait. Home's dim begins at its wait, not up to 30 s later. The weather view's UV gauge shows no marker when the UV index is unknown.

Apple TV opens at once with the lean declutter profile on. The profile stubbed Apple's MFi service, which the app's LG provisioning calls at every start, so the app waited 50 s and opened on a "reboot required" alert. The service is kept; it runs only when called.

The camera pop-up owns OK from the moment it appears. A held OK within 0.6 s of it showing opened Home's edit mode; it now reaches the pop-up's menu, with the press, its repeats and the release all the pop-up's. Cards keep their 0.6 s arming.

The weather view shows a dash for any reading the feed lacks (UV index was blank on page 1), an unreported sunrise is a dash tile without an arc, and the Actual and Feels labels shorten to fit their tile at any text size.

Settings › Sound shows the output the TV reports in use (the receiver over ARC) instead of LG's saved setting, which stayed on TV speakers while the sound went to the receiver. The Sound row's summary and the page's choice follow the reported route.

Home no longer dims the other cards and the dock when the focus enters the cards. The dim was nearly invisible on the set (cards 0 to 2 %, dock 12 %) and cost frames at 120 Hz; the focused card keeps its lift and highlight, and the dock's glass still lights while the focus is on it.

The scene's ceilings are 512 layers, 256 groups and 64 motion tracks, up from 256, 96 and 32. Home with Quick Settings and Settings reached the old 96 groups, and Quick Settings came up empty or rows of Settings went undrawn; the busiest screens now use 178 layers, 68 groups and 13 tracks. A group or track that does not exist costs nothing per frame and the compositor's maps keep their size. The log line for a build that did not fit says which ceiling it met and what is left of each.

A phone can be the TV's remote: the Phone remote plugin, off until switched on in Settings › Remote & pointer › Phone remote. A paired phone on the home network moves the pointer, clicks and scrolls, presses the remote's keys, types into the text boxes LumaTV's keyboard serves and runs LumaTV's actions (Home, Quick Settings, the guide, a channel, an app, the receiver's volume, power). Pairing shows a one-time code and its QR code after OK on the physical remote; the page lists the paired phones, each with Forget. Sessions are encrypted (Noise NNpsk0 with a key per phone) and the TV listens only on its private address, port 18733. Opening one camera's pop-up from the phone is not implemented yet. `docs/plugins/phone-remote.md`.

The Live TV tuner serves network clients with the TV on and another app in front. Every tune with Netflix playing returned the "tuner did not respond" slate: `utp`'s `changeChannel` asks LG's resource manager for the whole watch chain, which it refused while Netflix in 4K held all four video decoders. The tuner now plays the channel for its tables alone on LG's legacy broadcast service (`playSignaling`: the tuner and the section decoder), so the app in front keeps its picture and sound and the TV's last channel stays as it was. LG keeps that pipeline when the helper ends, so its id is kept on record and the next tune closes one a run left open. The TV's own Live TV still takes the tuner. `docs/plugins/live-tv-tuner.md`.

On the Home dock, Down from the top row always lands on the bottom row: on the tile directly below, or on the bottom row's last tile when the column has none (a 12-over-4 dock no longer stops at columns 5 to 12). Up keeps the same column.

Quick Settings never scrolls for the usual tiles: rows take a compact spacing when the roomy one does not fit, the list has no title (the signal chips and the clock share the first row), the profile avatars are 1.5 times larger with their names in the label type, and over Home the sheet runs from the gear down to 40 px above the bottom edge. The OLED and energy tiles size their control to their own values, so they no longer stack.

Quick Settings over an app stands against the right edge for the screen's whole height (40 px from the top, right and bottom) on reading glass; on Home it still drops from the gear. The full-width "Video … · Display sync" pill is now small chips under the title: size (4K, 1080p or the exact size), frame rate, refresh with a sync glyph, VRR, and the format badge's HDR/Dolby Vision mark. For HDMI inputs the readings come from the same service as LG's Game Optimizer (`utp.extinputs` `getVideoInfo`/`getVRRInfo`); it does not answer for apps, which keep `videooutput`.

Do Not Disturb holds camera pop-ups, plugin notes and toasts from outside senders (Home Assistant's `notify` among them); volume, input, receiver and LG's or LumaTV's own feedback still show. It is a Quick Settings tile with a card of durations (until turned off, 1 hour, 2 hours, until 07:00) and a minus-in-a-circle mark in the status bar with the time left. A held OK on a camera pop-up opens a snooze sheet: this camera or all camera alerts, for 15 minutes, 1 hour, 4 hours or until 07:00; OK, OK snoozes this camera for an hour. What was held is a "Do Not Disturb" group in the notification drawer, newest 20. "Let doorbell through" in Settings is on by default. The helper owns the gate and keeps its state across restarts. `docs/dnd.md`.

The camera pop-up's glass hides what is under it. At the sheet's own alpha (.91) a Home card's words read through the pop-up's controls; it now has the channel banner's reading glass (at least .985) over Home as over an app.

A camera pop-up with another app in front (Netflix, YouTube, Plex, Live TV, an input) no longer takes a hardware video window: its live picture is the compositor's texture, or stills when textures are off, and a pop-up that holds a window gives it back when such an app comes to the front. Over Netflix's browse screen the pop-up took the sub window's decoder; the 4K Dolby Vision title started 4 s later failed with error 600 when LG's policy took the decoder back, and Netflix dropped back to browse (TV, 2026-11-07 18:13). Home and LumaTV's own screens keep the window.

With the Denon receiver plugin on, the receiver is kept on for the whole time the screen is on, not only at the wake. The wake's one power command was all there was, and it was lost when it failed or came before the sound-output subscription answered, so the receiver stayed off and the TV played on its own speakers through four wakes (2026-11-07, 11:42 to 18:27). From 5 s after the wake a receiver read as off is turned on (backing off 5 s to 30 s) and set to the TV input; one that cannot be reached, or stays off, moves the TV to its own speakers until it reads on again, and one back after a power cut is turned on. A receiver switched off by hand while the screen is on is turned on once, then left off. Standby is unchanged. `docs/plugins/denon-receiver.md`.

The receiver is kept on after LG saves its own speakers as the sound output. About 1 s after the receiver leaves ARC (switched off, or off at boot after a power cut) LG saves `tv_speaker` itself; the plugin took that for the owner's choice, so neither the wake nor the keeper acted and nothing was logged (TV, 2026-11-07 22:07 and 22:15; the 2026-11-08 09:51 wake sent no power command). The output the TV is kept on is now remembered in `receiver-output.json`: a `tv_speaker` saved while the receiver is not on keeps it, one saved after the receiver has read on for 6 s releases it. A helper start with the screen already on (a reboot, a power cut) acts as a wake on the remembered output, an unreachable receiver is read every 30 s at most for as long as the screen is on, and each wake logs what the receiver read and what was sent. `receiver.powerOnMs` (5000) sets how long a power command has before the next.

Settings opened by the gear's long press closes the quick panel its tap opened 1.6 s before. The panel stayed open under Settings with its layers and groups, so Settings ran out of the scene's 96 groups: its focus plate and the profile chip went until the self-heal drew them again (TV, 2026-11-07 18:27, 17 "scene is full" lines). The compositor's `show settings` and the quick panel's own tile now open Settings the same way.

With the tuner's messages on, a request for a Live TV tuner in use gets 6 s of a slate saying who has it ("Tuner busy: Plex is recording Jeopardy! on 2.1 WSB-HD", "in use by VLC", or the TV's own Live TV) instead of a bare 503 `805 All Tuners In Use`; without the messages it is still 503. `GET /status.json` names the client holding the tuner (address, name, channel, since) or `null`.

The camera pop-up takes the shape of its camera's picture. Its picture box was 520 by 292 for every camera, so the video plane stretched a portrait camera (the Front Door's 480 by 640 stream) to 16:9. The box now has the shape of the stream as decoded, and before that of the camera's known size so the card does not jump: 330 by 440 for 3:4, 520 by 292 for 16:9, in a card 360 to 560 wide in the same corner.

The dock's top row names its focused app above the icon again on a card with no room to spare (7 of 16 grid rows, 379 px), and the bottom row below it. Since 18956f0b a name that would cross the card's top edge by 2 px went under the icon, over the second row; it is now pinned to the edge on its own side while it still clears the lifted tile.

The first frame of a screen the UI makes starts when its commit arrives. It started at the time the pacer had set from the cheap frames before it, and the Apps grid's first frame (45 layers over the whole screen, 9.1 ms to the GPU's end) missed its refresh at 120 Hz: the apps-grid gate failed 3 of 3 runs with 2-4 dropped frames. Waiting commits of 64 operations or more now start their frame at once, unless a drawn frame already waits behind the flip in flight; the gate passed 3 of 3 with none dropped.

The shell's UI runs ahead of plugins. The compositor starts the UI client at nice -10 (it ran at the helper's nice 10, level with every plugin); its threads that serve the helper lower themselves to nice 10. The helper's bulk work, the guide's fetches, the weather map's tiles, the tuner's streams and plugin processes, runs SCHED_BATCH. A burst of the helper's topics wakes the UI once and hands it each topic's latest value, where every event used to be queued and drawn in turn.

A recording played on from a camera hold hands over to live 250 ms after its last picture. The bridge ends a recording at the moment it was asked for and leaves its stream open, so the picture stood on its last frame until the 8 s quiet limit failed the session; a recording that ran out of pictures shortly before that moment stood about 2.3 s, as its stream was not yet quiet. A recording whose last picture is within 3 s of that moment is now over once 250 ms pass without another, whatever its stream still carries, and the full view asks for live at once.

The Live TV Tuner's first slate picture reaches a player at once. Its video packets said no length, and FFmpeg's demuxer, Plex's too, holds such a packet until the next one starts; they now carry it. FFmpeg's MPEG video parser also ends a picture only when the next one starts, and its decoder shows a reference picture only once the next one is decoded, while the slate's second and third pictures waited for the tune (0.4 to 0.8 s); slate pictures now go out two frames ahead.

The format badge no longer says FHD for a smaller picture. videooutputd first reports a new video as 1920x1080 with no frame rate or video info; that size is ignored, and a later size replaces the one before even when it has no mark (Live TV's 704x480 channels read SDR alone).

OK on a camera's live view holds the picture that is on the screen, whole. It used to dial a recording 2 s behind live and stop on its first picture; a bridge that re-encoded that recording began it between key pictures, so the held picture could be half green and blocky. Play now dials the recording from the key picture the held one was decoded from, 500 ms early, and a paused recording plays on the same way. A stream of another codec reloads the decoder and, like a flushed one, starts it at a key picture.

Settings › Home widgets says the width of a card set on Home to a width other than Small, Half or Wide (4, 6 or 8 of the 12 columns): the row reads "7 of 12 columns" under its name and marks no size, where it showed a blank tray. A size pressed still sets that size.

A game controller that is switched off no longer steers Netflix or YouTube. The 2.4 GHz receiver (054c:09cc) keeps its input nodes while its pad is off, every stick reading the kernel's initial 0, which on a 0..255 stick is held up and left, so the app kept scrolling left. When the compositor opens a controller whose four stick axes all sit at an end of their ranges, it writes a centred report into the device, which every reader of the node then sees; the pad's first real report replaces it, and nothing is grabbed, so games and GeForce NOW read the pad as before. The pad guard of 2026-10-25, which unbound the receiver's USB interface, lived only in `/var/lib/webosbrew` and went when that directory was made anew on 2026-10-30.

A layer made a picture in place (a label's text fallback) and dropped before the commit is deleted on the compositor. The drop took back the staged create and sent no delete, so the compositor kept the old layer and its count crept above the UI's until, at its ceiling of 256, it refused layers the UI took as made. Refusals are logged once per kind as `compositor refused:` and counted in the state's `refusals`; they no longer read as a full scene. Parts made once and kept are made again after a refusal, at once and then after 1 s doubling to 32 s: the status bar with the profile chip, Home's focus plates and the Settings focus plates, which otherwise stayed missing until the UI restarted. A group's pose after an unbind is sent even when it matches the estimate, since a compositor that took the commit late holds the track short of rest.

A picture's format shows as one compact badge in the screen's top right corner, 40 px in from the top and the right, as on LG's own: the resolution (4K, FHD, HD), a 120 or 144 Hz refresh, the dynamic range (SDR, HDR, HDR10, HDR10+, HLG, Dolby Vision) and the sound (PCM, Dolby Digital, Dolby Digital Plus, Dolby TrueHD, Dolby Audio, Atmos, DTS, DTS-HD, DTS:X, and 5.1 or 7.1 when LG names them) as glyph marks in the theme's ink on one pill, fading in for 3 s when a picture starts or its format changes. Each name is set in a rounded frame, like a key cap; Dolby's are the double-D with a small DOLBY over the kind. An HDMI, DisplayPort or USB-C input's sound is read from LG's input service as its INFO card reads it (`utp.extinputs` `getCurrentAudioCodecType`), and a change of the input's signal or sound brings the badge back. LG's own format toasts no longer show; their news joins the badge. The badge steps aside from the volume bar, the mute mark, the camera window, the cards and a toast, or stays down when nothing is free; Settings › Home & look › Layout of pop-ups moves it as its own item, and a place set there is kept. The badge, the toast and the volume bar take Home's glass, the chosen kind and depth, and follow the theme live; their text and marks sit on whole pixels. `ctl shell show toast format[:MARKS]` raises the badge for tests, and the gate drives it as the `format` kind and frames surface. `generators/gen-video-marks.py` draws the marks from Manrope.

OK pauses and resumes the camera full view. Live of a camera that records is held on its last picture and plays on from there as the recording; live of one that does not record stops on its newest still until OK goes live again; a playback pauses and plays. While held, a pause badge sits in the middle of the picture and the name pill reads "Paused". All cameras moved from OK to Down; Up opens the timeline, or the events and clips for a camera that does not record. Back still closes.

Camera stills whose scaled size has an odd side along subsampled chroma (a 4:2:0 1920x1080 still at 1/8 is 240x135) go straight to libjpeg. The TV's JPEG block failed every one of them and logged two kernel error lines each time, hundreds an hour while the camera tiles polled; the picture already came from libjpeg after the failure.

With the sound on the receiver, a volume tap no longer takes the Denon one step past the bar. Volume+ and Volume-, held or tapped, go to LumaTV's volume display alone, which sets the receiver's level; LG's audio service is no longer told of them, so its CEC step no longer lands 110 to 270 ms after that level and stays there until the helper puts it back about half a second later. A key the display has not counted within 250 ms, because it or the helper is down or the Receiver plugin was switched off, goes to LG's audio service as before, so the volume keys never go dead. Mute still goes through LG's audio service, as does a volume key while the TV or the receiver is muted.

A first-party plugin that panics stops alone. Each plugin's thread, and what the manager runs when a switch is turned, runs under a guard: a panic marks the plugin `failed` in `/v1/state/plugins`, with a `reason` that Settings shows under its switch, and the plugin starts again after 30 s, doubling up to 30 min while it keeps failing, or at once when its switch is turned. Before, the panic ended that plugin's thread for good while its switch still read on, and one on the manager's thread stopped every switch. A stack overflow, or a second panic during unwinding, still ends the helper.

Settings › Sound always lists Receiver, reading Off while the plugin is off. It was listed only while the sound went to the receiver, so with the sound on the TV speakers the plugin's switch could not be reached. With the plugin off, the receiver's volume line says that the plugin is off rather than that the receiver is not answering.

Guide data reads "Sign in to Plex for listings" while the TV is not signed in to Plex, as its status when Plex is the only source and as Plex's line when other sources run without it.

The toolkit's demo Home (`lumatv-rustui`) no longer has a Photos tile; the Photos plugin is gone.

The Denon receiver is a first-party plugin, `denon-receiver`, off until switched on in Settings › Sound › Receiver, which asks first as the Cameras page does; its address and web port are on the page's first tab. Off, the helper neither holds the telnet connection nor polls the receiver, the assistant's receiver control answers that the plugin is off, and the volume keys change the TV's own volume. `base.receiver` and its `enabled` setting are gone: a TV that used the receiver keeps it on with the same address.

The Scrypted cameras are a first-party plugin, `scrypted-cameras`, off until switched on in Settings › Home & look › Cameras, which asks first as the tuner's page does. Off, the status bar has no camera button, Home no camera card or Smart home camera tiles, and no pop-up shows; the helper neither signs in to the bridge nor reads its events, and its camera routes answer 409 `off`. The link and the page's choices stay. Ring's doorbell, a Scrypted camera, is part of it. A TV linked to Scrypted before keeps its cameras on.

Home Assistant is a first-party plugin, `home-assistant`, off until switched on in Settings › Home & look › Home Assistant, which asks first as the Cameras page does. Off, Home has no Smart home or At home card (its rooms and doorbell), Home Assistant's alerts stop, and the weather comes from the built-in source; the helper does not listen for the LumaShow integration on port 6054 or run the packaged program, and the On Home routes and the weather entity picker answer 409 `off`. The link and its token stay on the TV for voice, and the Bluetooth proxy and TV sensors keep their own switches. `onhome.enabled` in `helper.json` is no longer read; a TV that used Home Assistant (the packaged program, On Home, or the weather from an entity) keeps it on.

The screensaver's lines of what the cameras saw leave it as soon as the Cameras plugin is switched off or unlinked; they stayed up to their 30 minutes. The saver's other sources already followed their plugins: Home Assistant's slots and notices and the weather from its entity go with the Home Assistant switch.

Home's weather card no longer shows a black box over its hours after the weather source changes while the saver is up. The renderer copied a picture to its texture only when the frame as a whole showed it, but Home's floor (the picture of Home that pages copy while something is over it) drew the new hours under the saver with no texture yet, as opaque black, and kept it. Each plane now has the pictures it draws copied first. The bell's alert count no longer drops to nothing when the Home Assistant plugin is switched back on: the UI took the helper's `posted` notice, which carries one item, as the plugin's whole list, and now takes a topic's value only from `changed` events. The helper's warnings about old `helper.json` keys reach the log: they are said once the helper's own log collector runs, since a record sent with no collector is dropped.

The Plex account no longer hands its server and token to a Photos plugin (`POST /v1/plex/lend` and the Plex page's Photos row are gone). The TV cannot run that plugin, and the hand-off gave a plugin the account's token.

The first wake after a boot into standby (LG's Always Ready reboot) lands on LumaTV's Home again; it fell back to LG's compositor. The boot's compositor restart closes WebAppMgr and nothing starts it in standby, so bootd's launch of Home at the wake went to a WebAppMgr that was only starting, and SAM's preload that followed left the stub hidden with nothing on the panel. A watch started by the activation in standby launches Home again when nothing is in front after the wake.

The Gym camera's pop-up plays at its stream's rate (10.6 pictures a second on the set, against 0.4). Its LIVE555 firmware sends each P picture as one fragment that says SEI with the slice behind a start code, so only the key pictures reached the decoder. LumaShow's `rtsp-client` (291b111e) now splits such a unit and reads each part for its own type.

Camera pop-ups play on the video plane over Home as over an app. Over Home they were a texture, decoded by the feeder on the CPU and drawn by the compositor at every picture, since round 25 kept a 25 fps decoder off the main window; the helper declares such streams as 30 now. A camera whose listing gives no stream a size (Backyard and Gym, generic RTSP cameras in Scrypted) has its pop-up's stream read once from the stream itself, the description's or the first picture's parameter set, and judged by that, so it goes on the main window too: Backyard's H.265 768x432 pop-up played 11.4 pictures a second there and Gym's H.264 640x360 11.4 with `rtsp-client` 291b111e. In 2 of 10 full-view starts on the main window Backyard's stream sent nothing for 8 s after it opened, before any picture reached the decoder. A camera on a battery shows stills in its pop-up as before, and the cameras topic says `popupVideo: stills` for it. The compositor gives back what the UI engine held on the GPU when its client goes (63 MB at each restart of the client on the set) and removes the files a killed client left in its shared-memory directory. `tv-idle-probe.py` fails an idle window in which another client drew or a camera feeder ran, and its `event` mode reads LumaTV's share of a core in 5 s windows around a command.

A live camera stream that sends nothing for 2 s after it opens, before any picture, is dialled once more instead of waiting out the 8 s quiet time and failing; a stream that is up sends within 0.2 s. The silence comes before any decoder, in the reader the plane and the texture share, so Backyard stays on the main window. The camera pop-up's ids no longer start from 1 at each helper start: the shell outlives a helper restart and skipped a pop-up whose id it had already shown, so the restarted helper's first pop-ups never claimed a window.

Ambient light through Zigbee2MQTT can no longer stay dark after the helper starts. The output names its bulbs as its thread starts, and when that came before the helper had put the output in place the names were cleared and never sent again, so no capture socket opened (2 of 180 starts of a host test under load waited 60 s for one). The previous output's word is now dropped before the next one starts, and only the current output is heard.

The volume number no longer steps back after a held volume key is let go. LG still passes every volume key to the Denon over HDMI-CEC, and on the set the Denon took each of those steps 120 to 300 ms after its key, usually after the level the bar had sent: the bar took the receiver's report of its last level, then showed the late step and the helper's correction (36 then 36.5 after a hold down, 40 then 39.5 after a hold up; three of four one-second holds). The bar now keeps its number until the receiver has reported it with nothing else for half a second, or 1.5 s after the last key; an echo of an earlier level or a step never shows meanwhile, and a change made at the receiver shows after it. The helper puts a late step back as soon as no level has been asked for 400 ms, sends a level again when its command failed instead of dropping it, and a correction can no longer resend a level the bar has moved past. The first press after a quiet spell is a step of its own, counted from the receiver's level as soon as the helper confirms it, instead of being left to the CEC step.

Home holds 120 Hz under the Glazed and Frosted card glass. Those glasses blur the page under each pane, and the dock, the status bar and its buttons had pictures with the cards in them: every focus that dimmed or lifted a card made them again and drew the dock and the status bar whole (on the set, home-widgets dropped 58 refreshes with 34 intervals over 20 ms under Glazed and none under Liquid). A cached picture is now made again only for a change under one of its surfaces' bodies, and a cached surface shares the earliest picture that is right on its body (a glass surface's shadow is never in such a picture, so only a body drawn since is in the way): the dock and the status bar share the cards' picture of the wallpaper. Host, owner's theme and layout, home-widgets: frames over 80 layers 90 → 10 (Liquid 10), pictures made 136 → 42, every frame the frame drawn whole; the dock's top edge loses the cards' blurred spill (8 levels in 255 at most).

LG's Live TV plays when it is opened while the antenna meter or a stream has the tuner; it stayed black. Opening Live TV unrealizes the helper's pipeline, and letting go of it began by moving it back to the TV's last channel: a `changeChannel` on an unrealized pipeline realizes it again and takes the tuner and decoders back from Live TV, whose broadcast client then dropped 0.4 s after it connected. A pipeline the TV took, or one let go while Live TV is in front or running, is now only closed, and Live TV keeps the channel it opened; a stream still ends with *The TV is using its tuner*.

A restart to LG's compositor (`cutover disable`, and the fallback after a failed start) ends the input apps through SAM first, as the restart to LumaTV's did: HDMI 2 left in the background died with the compositor and kept its audio decoder port open, and Marquee could not play. `lumatv inputs release` is gone: it freed such a port by launching the input and closing it, and the launch woke the Apple TV behind HDMI 2 through CEC, which then claimed the input, and LG's input manager opened HDMI 2 again 5.5 s later with the port. `lumatv inputs` still reports the ports.

The Bluetooth proxy is a plugin, and a second one, TV sensors, puts the TV's own state on the same Home Assistant device: power state, screen, the app in front, its input, picture mode, the Live TV Tuner and its signal, SoC temperature, load and free memory, each sent when it changed (the temperature, load, memory and signal read every 30 s with the screen on, 60 s off), and nothing read while Home Assistant does not listen. Both are off until switched on in Settings › Inputs & devices › Home Assistant device; a TV linked before keeps its proxy on. `docs/plugins/ha-device.md` (LumaShow `esphome-api` 22f41389: the sensor messages).

Settings › Live TV Tuner has an antenna meter for aiming an indoor antenna: pick an RF channel, or the one the tuner is on, and the page reads the TV's demodulator about once a second. It shows a bar of the signal to noise in the verdict's colour (Good, Fair, Poor, No signal), a tick at the best reading since the channel was picked (Start over clears it), and the numbers: the lock, MSE, dB, packet errors and BER (n/a when the TV's 24-bit count is full, 16,777,215). Good is no packet errors at 23 dB or more, Poor is 20 or more packet errors a reading or under 19 dB (RF 29 read MSE 345-365, 81-255 packet errors and BER 320,000-585,000; clean multiplexes MSE 23-35 with none). The meter tunes only a free tuner, gives it up at once to a stream, a reception check or the TV's own Live TV (it then reads the channel they tuned and says why), and lets go when the page closes, or 5 s after the page last asked.

A channel whose picture is H.264 (or HEVC) is checked and streamed: *Check every channel* listened for MPEG-2 pictures only and called such channels No signal at 27 dB, and the first stream of one through slates ended at once. The check now waits for an H.264 IDR picture or parameter set as for an MPEG-2 sequence header, a channel not seen yet streams without slates from its first IDR picture within the same request, and the picture's type is kept in `tuner/channels.json`, so the next stream goes without slates from the start.

The TV signs in to Plex with a code instead of a typed address and token: Settings › Inputs & devices › Plex shows a QR code of Plex's link page with the four-character code beside it, a phone confirms it, and the page says who is signed in and which of the account's servers on the home network the TV uses (a choice when there are several). The sign-in is the helper's, kept in `plex/account.json` (mode 0600), and is the one Guide data's Plex listings and the Photos plugin use; Sign out ends it at plex.tv. Guide data no longer has Plex fields of its own; an address and token it kept are moved to the sign-in on the first start.

LG's screen saver no longer starts while LumaTV runs. The shell stays on tvpower's screen-saver lists whatever is in front and answers every request no; LumaTV's saver then comes up over Home or over any app, except over a video of any app, a live view or a cover. LG's saver had started over a film in Marquee, which, unlike Netflix and YouTube, does not answer tvpower itself. The saver no longer gives up a video after 45 minutes without a key (an HDMI player, a long film); that rule stays with the panel dim. The "LumaTV saver" switch is gone, and Screen Saver Standby Time now sets when LumaTV's saver starts. Once LumaTV stops or the Home-hold escape runs, its subscription ends and LG's saver is back. The compositor also pushes the foreground video windows to LG's screen manager whenever an app's video element is placed or goes, as LG's compositor does; it had pushed them only at scene changes, so the screen manager still saw an HDMI input's window while Marquee played.

Home Assistant asks for the Bluetooth proxy's key instead of dropping the TV. The proxy's Noise hello carried the TV's address as `AA:BB:CC:DD:EE:FF`, of which Home Assistant keeps 16 characters, so a handshake with an old key read as another device and Home Assistant stopped reconnecting. The hello now carries it as ESPHome's firmware does, `aabbccddeeff` (LumaShow `esphome-api` e79794ae).

With no key for 3 s, a commit of the system UI's (a camera's still, the clock's hand) waits for the UI's next step when that is at most 100 ms away, and is drawn in the wallpaper's or the sky's frame instead of one of its own. The helper's idle threads no longer poll: LG's log is read every 250 ms while it is quiet (20 ms while lines come), and the logging worker, the weather view's prefetch and the Prime assets front wait for their event or the stop instead of waking 10-20 times a second.

A camera's stills stream goes at the pace its askers show it: Home's tiles ask for one picture a second and no longer keep the stream at the Cameras grid's 5, which had the bridge encode and the helper read four pictures a second a camera that nobody showed. The grid, and a pop-up with no video, still get their own pace while they ask.

The gate times `settings-scroll` from the press of OK on "All settings": the quick panel acts on the press and Settings, up at once at 120 Hz with the panel cut under it, is drawn before the release, so timed from the release its first frame was the next key's.

Idle Home draws fewer frames. Every apply of Home sent the dock's glass, the status bar's pane and its five buttons again, unchanged, so the sky restating its paths (which needs no frame of its own) and applies that changed nothing else each cost a frame; the same pose or glass is no longer sent. A calm sky's slow sprites go at the moving wallpaper's 10 a second under the same limits a frame may move them (a cloud's soft edge a pixel and a half), so they are drawn in the wallpaper's frames instead of in frames of their own between them. On the host with the owner's layout, 22-26 frames a second became 13.5.

A plugin's program now leaves when the helper asks it to (switched off, or the helper stopping) and when its helper is killed. Programs inherited the helper's blocked termination signals, so neither SIGTERM reached them. A Home Assistant plugin left behind by a helper restart took the plugin's connection from the next helper's copy, and that copy from it, several times a second; the helper events (about 50 a second) and Home Assistant connections of each takeover took idle Home from 8 % of a core to 14-18 % and dropped frames at 120 Hz.

A channel's slates are its picture's size and rate from the first frame of its first stream too: a channel not seen yet holds its stream until its first sequence header (at most 4 s), as a size that changes within the stream (1080i slates before 2.1's 720p and 16.7's 480i) made Plex log "Error reinitializing filters" and restart its transcode. A client that asks again and again for a busy tuner is logged once a second with a count (VLC asked about 25 times in 1.3 s). The Guide data plugin passes over a picked source that is not set up (Plex without an address or token), says so on that source's line, and fills the guide from the next; its status no longer shows the unset source's words while the others fetch.

The Live TV Tuner shows what it is doing inside the stream: a player gets a slate saying the channel is tuning, with a bar, until its first whole picture, then the channel; a slate saying the signal is weak, with the TV's reading of it, whenever the picture stops or breaks up, and the channel again when it comes back; and a last slate when the channel gives up or the TV's own Live TV takes the tuner. Slates are MPEG-2 and silent AC-3 in the channel's own shape and the active theme, on the same program as the channel, so Plex keeps one session instead of failing with Error 16. The plugin's page has the switch for them (on), a list of every channel with how it came in last and a switch that leaves it out of the lineup, and a check of every channel's reception.

Fewer refreshes are missed at 120 Hz as Settings opens or walks its rail (session 11: settings-scroll 8). A panel sliding out goes at once when Settings comes up over it without a fade (from 100 Hz), where the quick panel's 110 ms slide went on under Settings opened from it. The rail counts a walk by the pace of its steps, so a walk at 110 ms a step makes its page once the rail rests and not every second step. The gate reads `burst_over20` off the compositor's ring, counting an interval only after a frame of a motion, and no longer quotes the trace's dropped count, which takes the frames the compositor draws ahead of their refresh for timer frames; `tests/host_budget.py` taps keys at `kb.py`'s pace and reads its bursts the same way. On the host (the owner's theme and layout) the guide has 6 frames over 80 layers where it had 9, and Settings opened from the quick panel is 1 frame from the press where it was 14.

A frame that changes nothing is no longer composed or flipped. After a motion ends, the shell's commits that change nothing on the screen (Home applied again for the focus's rest or an edge key, a lift freed at its rest pose, the floor brought up to date) each made the compositor draw what its next page owed and flip the same picture, 2 to 6 refreshes after the motion's last frame, which the 120 Hz gate counts as a refresh missed (session 10: home-widgets 6, home-dpad 1). The compositor now ends and answers such a frame without drawing when nothing moves after it or after the frame before and the screen shows the page composed last; `LUMATV_KEEP_UNCHANGED=0` draws them as before. Settings lifts its focused row at once when it opens, as a panel does, where the rail's first row lifted for 450 ms after the sheet was up. `tests/host_budget.py` reads each window's burst as the gate does and has the gate's `home-dpad` walk; on the owner's theme and layout the intervals over a refresh and a fifth go from 1, 4, 2 and 3 (home-dpad, home-widgets, quick, settings-scroll) to none, with every frame equal to the frame drawn whole. Not yet run on the set.

The helper can offer the antenna tuner to Plex as an HDHomeRun, off by default: the Live TV Tuner plugin, switched on in Settings › Inputs & devices › Live TV Tuner. Switched on, the helper listens on port 5004 (`hdhr` in `helper.json`: `port`, `bind`, `allowedNets`) for private networks only and answers `/discover.json`, `/lineup_status.json`, `/lineup.json` (the TV's own antenna channels, 57 on the set) and `/auto/v<channel>`, which streams that program as MPEG-TS with a PAT of its own. The TV has one tuner, so it reports `TunerCount 1` and refuses a second stream with 503, and the TV's own Live TV wins: a stream ends when Live TV opens (found by the foreground app, the media server's pipelines and the stream's own pipeline state, since stations share PIDs and the packets do not say it), and the channel the TV last watched is put back. A program with a copy-control or redistribution descriptor is refused with 403. The path is measured on the set in `docs/research/live-tv-capture.md`; Plex has streamed through it on the set.

The same lineup is served to players that take an IPTV playlist: `/lineup.m3u` (an M3U with `tvg-id` and `tvg-chno` set to the guide number) and `/xmltv.xml`, an XMLTV guide of the TV's own broadcast listings, read from `iepg` without touching the tuner and kept for 30 minutes. VLC, Jellyfin, Emby, Channels DVR, TiviMate and Kodi's IPTV Simple Client take `http://<the TV's address>:5004/lineup.m3u` and `/xmltv.xml`; `docs/research/live-tv-capture.md` lists where each asks for them.

Plex can change channels on the shared tuner. Plex asks for the next channel before it closes the last one, and every change failed with "Recorder: Error 16" while the first stream still held the tuner or was still giving the TV back. A client counts one tuner, so a new request from the client whose stream has it now takes it over: the old stream ends and the TV is let go before it is tuned again. A request that comes while a stream that ended still lets go of the TV waits for it, up to 5 s; another client is still refused while a stream runs, and the TV's own Live TV still comes first. The `streams` log line says how long the client waited for its first byte.

A channel that cannot start is refused instead of being streamed as nothing. 16.9's PMT names a picture and a sound that carry no packets, so the tuner sent only its PAT, the stream ended "Silent" after 5 s, Plex's transcoder asked for it again for 25 s and Plex failed with "Recorder: Error 16"; the channel Plex asked for next waited behind that transcoder's last try and was refused as busy, a second Error 16. The tuner now answers a stream once the program's first whole picture has come (an MPEG-2 sequence header, an H.264 SPS or IDR), within 5 s, and the stream starts at that picture, after the program's PAT and PMT: Plex's transcoder logged "Invalid frame dimensions 0x0" for the pieces of pictures before it. A refusal is 503 with `X-HDHomeRun-Error: 807 No Video Data` and says which: "no signal" (no lock within 3 s; it was 10 s), "weak signal" (a locked multiplex whose tables do not come whole within 8 s or whose picture does not within 5 s, or that the demodulator counts packet errors on, as RF 29's 16.x channels at 21 to 255) or "not on air" (only a clean multiplex whose whole tables do not list the channel, or that carries none of its picture). A weak multiplex's tables are read again until they come, the channel table's sections kept across repeats, and nothing of a refusal is kept: the next request tunes again. Every refusal names its HDHomeRun error (801, 805, 806, 807, 811). A request that is still being tuned gives the tuner up at once when the same client asks for another channel. The tune no longer sleeps 2 s after the lock (`hdhr.settleMs` is gone) and asks for the lock every 100 ms; the `streams` log line gives the tune, the tables and the wait for the picture.

Live TV Tuner is a plugin of the helper's own that asks first, listed with the other plugins. Its page says whether the tuner is idle, streaming a channel or busy with the TV's own Live TV, gives the three addresses a player takes and the networks answered, shows the name players see, and warns when Always Ready is off (a TV switched off then sleeps and nothing answers). The switch asks in the plugin's own words, and the approval of exactly those words is kept in `plugins/enabled.json` (`firstParty`), written only by the TV's own Settings (`POST /v1/plugins/live-tv-tuner/switch`). `base.livetv` is gone: a TV that had it on comes up with the plugin on and the same name. The engine is its own crate, `lumatuner` (`helper/tuner`), with the TV's luna bus, the configuration, the clock and the log passed in, so a standalone app for a rooted LG TV can run it (`docs/plugins/live-tv-tuner.md`).

The Live TV guide and the channel banner can take a week of online listings for a US zip code, off by default: the Guide data plugin, switched on in Settings › Inputs & devices › Guide data. Its sources, in the owner's order, are the owner's Plex server (its Live TV & DVR guide; the Photos plugin's server and token serve when the page has none), Schedules Direct (an account; built against its documentation, not yet tried live) and the free Gracenote grid that TV listings sites use. The first source with a programme for a time wins it and the broadcast's own listings fill the gaps; for 30311 Plex and the free grid each match 53 of the set's 57 channels. Listings are kept on the TV and refreshed at most every 6 hours, and the Live TV Tuner's `/xmltv.xml` serves the merged guide while the plugin is on. A plugin's secret field (the Plex token, the Schedules Direct password) is now typed in Settings and handed to the plugin alone, never kept in the settings. `docs/plugins/guide-data.md` describes the sources and their tradeoffs.

Settings frames cost the UI process less at 120 Hz. Home's cards are brought up to date once a second while Settings, the display lab or the guide covers Home, and at once when the cards are made again or the sheet goes, where each change of the sheet used to draw them again (0.5-1.3 ms of the shell's thread on the host, most of it the Smart home card). The helper's events that arrive together (a page being made asks for five or six answers) are taken in turn and drawn once. Home asks for no camera still while something is over it. Each icon's mask is loaded in the quiet after start-up, 3 at a time, and a tile's plate is made once; both are the same pixels as before. From 100 Hz the rail and a page made new are made 24 layers to a draw, the row in focus first and then the rows in view, and the rest one refresh later. On the host, walking Settings as the gate does (the owner's theme and layout, 120 Hz), the most layers in a frame fell from 69 to 59, the most of the shell's thread in a frame from 6.7 ms to 3.5 ms, and the shell's thread over a window by a third to a half. Not run on the TV.

An idle Home costs the compositor and the UI less, for the same pictures. On the host (the owner's theme and layout, the wallpaper's motion on, a calm sky) the engine takes 8.5 ms a second where it took 10.7 and the UI's shell 3.6 where it took 5.3, and every frame is the frame drawn whole; on the set session 7 had the compositor at 7.2 % and the UI at 4.4 % of a core, and 4.6-5.3 % and 2.8-3.3 % are predicted from it, not measured there. The loop no longer counts the UI's commits, its reports, the shell channel and luna answers as busy, so it sleeps between frames (124 ticks for 24 flips); the engine saves the context's GL state only for the calls that reach the GL (`LUMATV_LAZY_SCOPES=0` takes it for every call again); a calm frame (3 refreshes or more after the last, nothing animating) copies what its page owes and draws only what it changed (`LUMATV_AMBIENT_COPY=0`); a plane with no layer is not accounted. The weather sky restates its paths without an apply of Home or a report, and an apply no longer copies each camera's still, makes the layout again for every card or counts the smart-home tiles by copying them. `tests/host_budget.py` has an `idle` surface and `--sky`, and `ctl status` and `tv-idle-probe.py` split the engine's `other` into `scope`, `step` and `finish`. `docs/research/idle-cost-result.md`.

A Ring doorbell's full view waits for the camera instead of giving up. The bridge marks a camera on a battery (`battery` in its list, from Scrypted or the owner's setting) and gives its live call 45 s to join; the helper waits up to 45 s for the first picture (it was 8.5 s) and loads no pipeline until the picture's description has come. The view shows the camera's latest picture with "Connecting…" and Back cancels, hanging the call up. A camera on a battery is dialled only when the owner opens its full view or presses Connect or Try again: never by the grids, the Smart home card, the camera list, a pop-up, a swipe to the next camera, a retry timer or a dropped stream; the helper refuses any other call (`battery_still_only`). `tv-camera-rate-probe.py ring` measures the time to the first picture and the panel's rate.

A camera view falls back to NDL's pipeline when the ES player fails. If the ES load is refused, or the feeder has taken no picture 4 s after the first was sent, the helper loads the same camera once on NDL, shows no error and logs the reason. The pipeline that worked is remembered for each camera until the helper restarts, so later opens of it start there. A camera that fails on NDL as well shows the usual error.

A camera's view no longer takes the TV's game picture mode. NDL loads its ES player with `lowDelayMode` and `videoInfo.isGameMode` true and has no call that changes either, so the TV took its game picture mode (`sdrALLM`: colour temperature -50 to 0, backlight 75 to 90) from a view's first picture to its last, and from every clip the feeder played on the main window. The feeder has a new `es` pipeline (`GF_PIPE es`, `--pipe es`): the same ES player loaded through the starfish library with NDL's options field for field, without the game declaration. The helper asks for it for every main-window camera load; GeForce NOW stays on NDL, which is a game. `--low-delay 0` loads it with `lowDelayMode` false. Host-tested against the load the set logged for NDL; not yet on the set: whether the mode then holds, whether `lowDelayMode` alone takes the game mode, and the picture's latency. `tv-camera-rate-probe.py picture` plays one clip through NDL, the ES player and the ES player without low delay, and `camera` reads the mode and the load over a real view.

The TV install builds and stages the camera feeder. `build-tv.sh` puts it, its decoder libraries and `feeder.sh` in the bundle's `feeder/` and writes `HASHES` for `bin/*` and the feeder; `cutover.sh install` updates an installed feeder from it.

Home's dock lists an HDMI port once. LG lists a port once per CEC device behind it (HDMI 2: the receiver and the Apple TV), all with the id `com.webos.app.hdmi2`; the first stays. `tools/wx-memory-probe.sh` now runs on the TV: the UI process is `lumatv-ui`, its picture directory is read from `LUMATV_UI_SHM`, the helper is the worker and not its supervisor, and the compositor's `ctl` goes through the bundle's loader.

The weather view's map and radar load only what the screen shows and give all of it back when the view closes. The helper cuts the base map and each radar frame into one picture of the cells that cover the view at the zoom's nearest half level (`GET /v1/wx/pic`, which replaces `/v1/wx/map` and `/v1/wx/frame`), keeps them in byte-capped caches (map cells 16 MiB, vector tiles 8 MiB, radar tiles 3 MiB, the drawn cells also on the disk), fetches vector tiles four at a time (a cold screen is complete in 2.1 s on the host, was 8.0 s) and drops the work of a view that has moved on. The page holds four pictures (the map, a coarser one under it, the radar frame on show and the next) and the loop steps when the next is in. Closing the view frees every picture, layer, cache and thread: the helper is back to 6.8 MB resident on the host (was 23 to 39 MB) and the UI to within 1.7 MB (was 26 MB until glibc's mmap threshold was fixed at 1 MiB). Vector base maps were measured and not adopted (`docs/research/weather-map-result.md`). `tools/wx-memory-probe.sh` checks the same on the set. Not yet run on the TV.

Home's weather sky is drawn at the rate its motion needs, and the compositor sleeps between its frames. On an idle Home the sky held the screen at 120 flips a second, the compositor at 24.8 % of a core and the UI at 6.8 % (3.1 % and 1.9 % with the sky off, measured on the set 2026-11-04). `Request::Animate` carries a step (protocol 15): the engine wants a frame for such a motion at most every step, draws the layer where the motion is at that time, and a commit that only restates these motions asks for no frame. The UI gives each sprite the longest of 66, 33 and 16 ms in which it moves at most 1.5, 4 and 5 px: a calm sky is 15 frames a second, snow and wind 30, rain 60, and the weather view's rain stays at every refresh. The compositor's loop sleeps until the step is due (at most the slowed tick's 100 ms; `ctl idle 0` keeps the panel's rate), and the UI is sent a frame event only when the frame shows a commit it has not been told of. On the host the sky's frames fall from 120.0 a second to 15.0 to 18.1 for clear, partly cloudy and cloudy skies, 30.1 and 34.1 for wind and snow, 60 for rain and storm. Not yet run on the set: `compositor/tools/tv-idle-probe.py run` measures both processes' CPU over 60 s, `compare` sets two runs side by side, and `ctl status` shows the engine's CPU by phase and how the loop's ticks were spent. The cost model, the hardware paths (a separate plane, a reduced-resolution page, AFBC and a decoded video loop do not reduce the CPU of a frame) and what is untested are in `docs/research/sky-cost-result.md`. The `home-idle` gate surface no longer sees the sky's frames as animated ones.

Home no longer stalls the UI for 14 to 20 ms twice a second when a Smart home card shows cameras. Each camera's still was fitted by a per-pixel sampler at its own size, laid over a cleared layer by a second per-pixel pass, scrimmed in floats and repainted for every camera whenever either arrived (13.5 ms of the UI thread on the host); a fit at the picture's own size now copies rows, the layer takes the picture as it is, and a cell repaints for its own camera's still (1.1 to 1.8 ms). `tests/host_budget.py --owner DIR` runs the walks on the owner's theme and layout with the cameras' stills, and lists the shell's own CPU time for each frame.

The Front Door doorbell opens in the Cameras full view on its first try, at its main stream. Its main stream (1920x2560, portrait) was outside the main video window's 4096x2304 box, so switching to it ended the view's own claim as too big, the compositor closed the window, and the feeder that owns the window went with it; the session that was started at that moment wrote to the dying feeder ("an earlier write to the feeder failed"). The retry had a new feeder and the 640x480 low stream the bridge fell back to, which is really 480x640. A portrait picture now fits a window whose box turned fits it (`Need::fits`); the full view asks the bridge for the main stream with the box turned for a portrait one, and without a codec list when Scrypted names none for the stream (the bridge counted such a stream's fit as unknown and took a smaller one that named its codec). A feeder that breaks under a session is replaced once, with the picture in hand, and nothing is shown of it; the log says how its process ended and its last lines, and the error names the first write that failed. A stream declared at another size than it is (the doorbells' low stream, 640x480 for 480x640) loads the pipeline for its real size from its second start, not the declared one and then the real one. The main window decoding a portrait 1920x2560 picture is not yet checked on the set.

In the full weather view Right goes to the next page and Left to the one before, with a slide the way the key went; Down no longer pages, and Up and Down scroll only a page that has something to scroll (none yet). The pages are one group each, slid by a compositor motion track, so a key costs one request. On the map page Up and Down zoom in and out and the Magic Remote's wheel zooms smoothly (the compositor eases the scale, about the pointer when it is shown and the middle of the map otherwise), from the opening 475 km view in two levels and out to the globe, where it stops; the "1 Local / 2 Region / 3 Globe" chips and their number keys are gone, the channel keys step the loop a frame, OK plays and holds it. Left and Right no longer scrub the map or turn the globe.

The Smart home card has no heading; its items take the room. A notice is said on the item in front.

Home's status bar is centred along the top by default, and its place is the owner's. It is an item of the Layout of pop-ups editor like the volume bar (`layout.overlays.statusbar` in the theme: an anchor along the bar's row, left, middle or right, and an offset along it), with the pill as its stand-in in the preview, read each time Home draws. Every popup of the bar grows out of the frame its button has in that layout when the popup opens, and its body sits under the button: the camera list, the notification drawer and Quick Settings have their middle under the button's middle and their top just under the pill, kept 40 px from the screen's sides and 56 px from its foot (shorter where the room under the pill runs out, their columns scrolling in what is left). Quick Settings and Who's watching, which slid in from the edge and appeared at once, now grow out of the gear and the profile chip; Who's watching stays a full page. The status bar is in no other item's way in the editor: every pop-up covers it while it is up.

The status bar's glass can be spread across the whole width of the widget area. Full width is a switch in the Layout of pop-ups editor, the first button of its panel when the status bar is chosen, stored as `layout.overlays.statusbar.full` beside the anchor and offset and read each time Home draws. The glass then runs from the cards' grid's left edge to its right, and the buttons stay grouped where the anchor and offset put them inside it (left, middle, right or moved). The popups still grow from each button's laid-out frame and sit under it, and the D-pad order is unchanged. The editor draws the glass across the row with the buttons over it; its `/v1/placement/editor/button` route takes a button by its place in the view's `buttons`, and the layout and editor views carry the `glass` of each item.

The Temperature row on Home & look now sets the weather's unit. It wrote `weather.units` in theme.json, which nothing read, while the weather feed obeys the helper's `base.weather` `units`; the row now reads and writes that setting (as the ZIP and source rows do), and the helper moves an older `weather.units` out of theme.json and every profile's theme into it at start, unless a unit is already stored. `weather.units` is no longer a per-profile key.

Home's stub can be a native program instead of a web page: `lumatv homestub-kind native` puts a 13.7 KB static aarch64 program (`homestub/homestub.c`) in the web stub's place, one transparent pixel on a card of LG's Home id, where the web stub is a 32 MB WebAppMgr renderer. The web stub stays the default and the way back (`homestub-kind web`, or no file); a native stub that does not start is replaced by the web stub and the setting goes back to web; the escape, `compositor off` and the boot's faults take out whichever kind is mounted. `tools/homestub-native-tv.sh` tries it on the set in about four minutes and puts the web stub back whatever happens.

The compositor raises the native Home stub's card itself: on the Home key, in the key's own pass (SAM's relaunch of the stub took 0.77 s on the set and ended the process; the host measures 6 µs), and on SAM's `launch` and `relaunch` life events for Home, since SAM did nothing for a `luna-send launch` of Home over an app. A card the stub covered stays covered while SAM ends the stub and starts another. LG's Home and the web stub are untouched; the program announces itself with the window property `lumatv.homeStub`. Run on the set once, 16 of 18 checks passing, before this; `tools/homestub-native-tv.sh` checks the raise and the restart.

The Power key goes to standby on its first press while LG's screensaver is up. tvpower keeps `state` at `ACTIVE` through its saver and names it in `sub state` (`screen saver`), which the compositor did not read: the press asked for standby and woke the screen in the same instant, and the key went to the saver's app, which answers a key by waking. The press is now neither given to the saver's app nor a wake, and the journal says when tvpower's sub state changes.

LumaTV's saver and the panel dim keep off a video by what the display holds, not only by what an app says. The compositor reads `videooutputd`'s sinks at all times (it did so only while the video-window switch was on): a connected sink that is not LumaTV's own (an app, an input, LG's Live TV), a granted camera claim or an exported video element keeps the panel bright and tells the saver, which still answers tvpower's question no (LG's saver must not start there either) but does not draw over it, and goes down if a video starts under it. The saver does not draw over the Cameras viewer or the camera pop-up, or while a full-screen window covers Home. LG's own `Screen Saver` state is still drawn whatever this says. A paused video keeps its sink and so counts here; LG's policy decides whether it may be covered.

A `videooutputd` sink keeps the panel dim and the saver off only while its app is the foreground card and the sink's status or the remote has moved within 45 minutes. A sink left behind by an exited or crashed app, or one whose `appId` is not the foreground's, no longer disables burn-in protection; the journal names the sink and the reason.

The idle timers and the saver count every device the set has, not only remotes and keyboards. A mouse, a game controller (its buttons, a stick or trigger moved a quarter of its range, the hat) and a phone remote's touchpad or scroll reset the countdown and wake a saver that is up, as a key does; the compositor reads them for that and routes nothing from them, and a controller's motion sensor, whose resting noise would never let the TV idle, is left alone. A notch of the Magic Remote's wheel counts under `remote.pointerShow` `movement` too (with the cursor hidden it counted for nothing). These devices do not keep the loop out of its slow tick.

LG's screensaver can no longer hold the keys for good. A key that finds it up asks tvpower to end it; a call with no answer in 2 s is made again, a refused one (tvpower said "power is busy" in the first checks) is asked again every second without another key, the saver's app is asked to close after 3 s, and after 6 s its window is hidden and the keys reach the app under it. A key that arrives while tvpower says `Screen Saver` and the window is not mapped yet is the saver's too. The OLED care no longer dims, shifts or samples the app under LG's saver.

The compositor makes its subscriptions to LG again when they fail. The idle timers (`nop/getTimerInfo`, which carry the saver's 180 s, the no-signal power-off and every other LG idle timer now that the compositor runs them) and tvpower's four registrations were made once at the start: a service not up yet, or restarted, left them dead and silent. A refused one is made again after 1, 2, 4 ... 30 s, one with no answer after 10 s, and the timers' every 10 minutes. `ctl status` has a `power` object with tvpower's state, the timers and when each is due, the subscriptions, and the saver's wake counters.

The stock recovery puts the panel's OLED pixel brightness back from `paneldim.json` when a hung compositor was killed under a screensaver dim, without waiting for the helper.

A Settings switch shows its value from its first frame. A row made when it scrolled into reach, when a page or category opened, or when its words changed built its thumb at the off end and slid it to the stored value, so an on switch seemed to flick off and back on. A switch now glides only when its value changes; a slider's thumb likewise only moves when its place or lift changes, not at every frame.

Home's dock reads like text: Right on a row's last app goes to the first app of the next row, and Left on a row's first app goes back to the last of the row above. The dock scrolls to the row on its usual spring and the focus stays inside the card. The two ends of the dock hold. A tile's name pill grows with the text size and goes to the side of the tile where the card has room for it (at 200 % text over the neighbouring row's edge), so it is never cut by the card.

Home held for 10 seconds, the supervisor's escape to LG's Home, ends everything LumaTV started and not only the compositor and its UI: the helper and what it started, the colour reader, the video-plane player, the camera feeder, the card and GeForce NOW apps, and the scripts that start and look after them (the tool, the boot worker, a service's own supervisor). All of it is stopped before any of it is killed, so that nothing starts again what was killed; LG's programs, the recovery and other apps are not touched. The escape is no fault, so it counts no failure, and its stock UI hold now lasts for the rest of that boot and no longer: the next boot starts LumaTV again, where it used to stay on LG's compositor until `lumatv compositor on`. The LumaTV app in LG's launcher starts LumaTV when it is opened while LumaTV is not the compositor, with no key pressed. It waits for a recovery of LG's Home that is still running, and a start that fails is shown with its reason, "Try again" and "Open LG's Home". Not run on the TV yet.

The Smart home card's lamps, fans and thermostats take what lumashow-ha 0.3.1 sends. A lamp's colour wheel marker stands at the hue the lamp says (`hs_color`), a lamp showing a white has no colour on the ring, the warmth track runs between the lamp's own limits (the owner's run from 1200 K to 6535 K, and the helper asks for a white inside them), and the effect chips are all of its effects, up to 128 (a floor lamp lists 111; a list was dropped whole above 16). A thermostat has a sheet of its own: the room now with what the thermostat is doing and the humidity it reads, the set point (or the two of a range) with a step down and a step up, and the modes as chips; it asks the helper for `temperature`, `range` and `hvac_mode`, which become `climate.set_temperature` and `climate.set_hvac_mode`. A short OK on a lamp, fan, switch or scene that Home Assistant lets the TV do nothing to (no control allowed for its kind in the LumaTV entry) sends nothing and says why for a few seconds, where it opened a sheet with nothing on it. The colour sheet's calls are paced inside the integration's 10 calls in 10 seconds: a quarter of a second apart for the first three of a turn, then one in 1.5 s with the latest value.

Home's status bar has a camera button beside the bell. OK opens a list of every camera in the notification drawer's place, growing out of the button: a small live picture and the name of each camera, Up and Down through the rows (a half row of the next shows under the last whole one), OK on a row opens the Cameras viewer on that camera, Back closes the list into the button. The pictures are stills from the helper's snapshot route, 160 by 90, not video: the focused row about 8 a second, the other rows in view 3, the row beside them 1, the first four rows asked for while the focus rests on the button so the list opens on pictures, and nothing asked after it closes. No decoder or video window is used, so the panel is not retimed and at most 8 still streams are open. On the host: 760 frames, at most 37 layers (4.6 ms of 8.3), work at most 5.2 ms. Not yet checked on the set (`docs/research/camera-list-result.md`).

Home's status bar is grouped by purpose and ordered for the D-pad: Search, Cameras, Notifications and Quick Settings (actions) with the profile chip last (who is watching), one pill that hugs its buttons, 8 px between buttons of a purpose and 20 between purposes. The glyphs are drawn from Lucide's vector paths at whole multiples of its 24 px grid (24 px with a 2 px stroke, 48 px with 4 at 200 % text) so every stroke is on whole pixels, the buttons are flat glass without the light and shade copies that read as halos, and the bar's edges and the chip's width are whole pixels at every text size. Home opens its focus on Search, so Down from it lands on the weather card.

A Home at rest draws a few frames a second, from the clock's hand, instead of one at every refresh. Two faults did it with the motion off. A closed channel guide reported a fetch due at 0 for good (its page is set when its surface is built, before the model has a clock), so the shell's loop turned at full speed and each turn committed Home's poses again, a frame of the compositor's each and about half a core of the UI. And after Home's last change the engine's floor was never brought up to date, because a page that owes nothing counted as Home drawn straight into it, which asked for a frame at every refresh that drew nothing. On the host with Nitin's cards, the wallpaper and the weather sky still: 120 frames a second before, 4 after, the UI at 0.6 % of a core instead of 52. The weather card's sky still draws at every refresh while it moves (theme `weather.animated`, on by default, and not under reduced motion).

A camera stream whose parameter set says 25 fps (or 50, or 100) made the TV's kernel set the panel to 100 Hz at its first picture and leave it there after the view closed. The panel follows the rate the decoder reports, which it reads from the stream's parameter set, and not the pace the pictures arrive at, so the helper now writes 30 (60, 120) pictures a second over the rate in the key pictures it hands the feeder, H.264 and H.265, keeping the camera's own tick; the decoder should then report a rate the panel keeps 120 Hz for. A stream on a texture or the sub window, one at any other rate or with no timing, and a parameter set the helper cannot read back the same, are sent as the camera made them. One log line says when a stream was re-declared. Host-tested (the parameter sets match ffmpeg's bitstream filters bit for bit, and the decoder library on the host is given the new rate); `compositor/tools/tv-camera-rate-probe.py` is the TV check and has not run yet, and `docs/research/vwin-refresh-result.md` has the evidence from the kernel and the set. The compositor's retime clip (`retime.rs`, `ctl retime`, `--retime`) is removed: a 30 fps black clip under Home brought the panel back to 120 Hz, and the TV took it for a game stream, changed the picture mode and flickered the screen, as it does for any video the NDL pipeline plays on the main window. The helper's earlier check that wrote `/proc/lg/de/fr_rate` (`frameRate.returnOnHome`) is removed too, since the firmware ignores that write with and without a source, and a `frameRate` key in `helper.json` is refused like any unknown key. An app's own 25 or 50 fps video still leaves the panel at 100 Hz until the next video starts.

The channel guide: LG's TV Guide rebuilt in LumaTV's look over the live picture, from LG's own guide service (`iepg`). Every way into LG's guide opens it instead, and LG's is never drawn while the shell runs: the Guide key goes to the shell while Live TV is in front, so LG's guide is not even launched, and List, Live TV's menu entry and the banner's Guide button, which launch LG's guide through SAM, are answered by the compositor, which leaves LG's window out of every frame from its first commit, asks the shell for its own guide when SAM reports the launch, and has SAM close LG's app. LG's guide is stock while the shell is not running. The Scheduler is an app of its own and stays LG's; this guide has no scheduler or recordings page yet. Rows are channels (the antenna's at once, the internet's on the Internet chip) and the grid is time; the arrows move between programmes and channels and the view scrolls only as far as the focus needs, on springs the compositor runs, so the app draws nothing of its own in the frames of a scroll. CH+ and CH- page, the Magic Remote's wheel moves a row, OK tunes a programme that is on the air and opens a sheet for any other, Info opens the sheet, and Back closes it, then the guide. Only the programmes of the rows and hours on the screen are asked for, a few channels a call, and a channel without listings says so. `docs/research/channel-guide.md` has the design and the TV check list.

The channel guide's layout follows rules instead of cases, and reads clean at 100, 150 and 200 % text in both looks. A title is said in the part of its cell the screen shows: whole, else its first letters and an ellipsis, else nothing, so no title is cut by the grid's edge or runs under the next cell, and a cell of a few minutes is a divider and not a fragment. The titles of the first column, the words of the times over them and the pinned title begin in one place, and the title "Guide" and the filters stand on one baseline. The line of now no longer runs through the rows (it crossed the title of nearly every first-column row): the ruler has a band under its words for the marker of now, and the programme on the air has a rule of progress that ends at now. The lit plate keeps off the grid's edges and the next cell, a channel with no logo says its call sign on a tile with an edge, and the detail sheet is as tall as what it says over a page that its scrim hides (it kept room for five lines of description and showed the page's words cut beside it). The layout lint reads the cell of each title, the lines of the grid and the plate, and the surface tests hold the guide to it over looks, text sizes, clocks and places, with edge channels the make-believe set now has (a ticker of 5 to 30 minute programmes, a long name, no logo, no listings). `tests/render_rust_guide.py` makes 36 pictures.

The frame gate (`tv_gate.py`) turns camera pop-ups off before its surfaces and puts them back after, with the `X-Luma-Client` header the helper's settings route requires (the documented step was refused, so a run had pop-ups on), and ends with `gate.sh refresh auto`, also after a failure: `refresh 60` and `120` leave the compositor's refresh policy manual, which kept Marquee at 60.

The compositor opens input devices that appear after it started, and opens a device made anew. lginput2 makes its virtual devices (`Smart Remote RCU Input`, where Home Assistant's and the phone apps' keys arrive, and `LGE Network Input`) anew at every wake from standby, and the compositor had read only what it found at its start: from the first wake on those keys went nowhere, the idle timer ran out and the screensaver came up. `/dev/input` is watched (inotify, with a look every two seconds as the back-stop); a new `event*` node with keys opens, on its own seat, and a device made anew goes back to the slot and the seat of the one that went. Game controllers (no keys below `BTN_MISC`) are left to the games, whose sticks and gyro would move the pointer. The perf gate asks the compositor whether it has the key device open (`kb.py --device`, `/proc/PID/fd`) and stops with a message when it has not: the 2026-11-04 120 Hz gate, whose keys never arrived, timed the saver's 10 Hz sweep (69 to 819 ms to the first frame) with nothing animating.

The compositor's look at `/dev/input` no longer holds its loop for 115 to 178 ms every two seconds (the compositor's own drops in the 120 Hz gate). Every look opened each `event*` node that was not open: the 18 nodes LG's init makes with no device behind them (`event14` to `event31`) each ran `modprobe`, and the nodes of the game controller and the touchpad, which have no keys, were closed again, each close waiting for an RCU grace period. A node is looked at when it is new or has changed (its link in `/sys/class/input`, its inode and change time); a node with no device behind it is not opened.

The frame gate no longer reads a trace whose ring overran as a display that was off. CPU 0 takes every device interrupt; with a USB game-controller dongle polled at 1 kHz, the network and video decode it filled its 8 MB ring in 8 to 12 s, so a capture began without its first 0.1 to 4.8 s and the OSD interrupt seemed to return where CPU 0's events begin (first frames of 474 to 1323 ms on 2026-11-04; round 11's Dolby Vision finding was the same). A window that begins before every CPU's events are in the trace, known from the dump's header, is not read for its first frame, burst or OSD interrupt and fails `trace_complete`. The ring is 16 MB a CPU, and `cpu_idle`, which nothing read and which was a quarter of CPU 0's events, is no longer traced. LumaTV's own GPU jobs are not counted as an app's drawing, which had every key capture run three times (1387 s for 873). The gate measures the panel (`DE2VSYNC`) before it starts and stops when it is not at the asked refresh, which the TV had re-timed to 100 Hz for a camera pop-up.

The shell's repeating requests (`[helper] GET /v1/cameras/N/frame` for each still, `[channel] POST /v1/ui` for the state report) are logged to the RAM log three times a minute per route, with a count of the rest on the first line after the minute. They were a quarter of its 1 MiB. The host harness prints every one as before.

A camera's label on the Smart home card sits on a plate of the theme's canvas colour, as strong as the contrast lint needs over any picture (dark text on bright foliage in the light look was hard to read). The camera full view's dimmed backdrop uses the grid's tile of the camera until its own still arrives.

The Downstairs door (a Ring doorbell) plays in the full view and has a picture in its grid tile and behind the video. Scrypted gives that camera's WebRTC stream to one client on its own machine, so the address the bridge handed out was refused from the TV. The bridge (0.2.1, `lumashow-scrypted`) is that client, as Scrypted's HomeKit plugin is, and serves the stream on its own RTSP address; its pictures are Scrypted's `takePicture` snapshots, a new one a minute because each wakes the battery doorbell. The doorbell starts a session in 0.6 to 3 s, in about 10 s, or not within 20 s, and the TV waits about 7.5 s: a slow start shows the note, and "Try again" within 20 s takes the start over.

Live TV's channel banner is LumaTV's own, in the Lucent theme, and one slim strip centred above the subtitles' band, where the toasts rest: the station's logo (its call sign's letters where it has none), channel number and name, and what is on with its time and how much is left, for five seconds at a launch and at each channel change. INFO, which Live TV no longer opens its own card for, grows it for eight seconds with what the programme is about, what is next and its marks. At 100 % text it is 800 by 114 where the first was 1457 by 154. Its glass is the theme's sheet, no more than 1.5 % see-through, so the print of an ad behind it does not read through its words (every word reads at 4.5 to 1 over a white ad with black print), and "No information" is said quietly, with no time and no line. LG's banner is left undrawn on Live TV's picture while this stands in (`POST /v1/mask`, `mask.rs`), from a CH+ or CH- press, from each channel change and at a launch, for as long as LG's lasts: the bar, and the grey "Guide" button LG hangs under it at a launch, a view of its own outside the bar's rectangle. It is given back when the UI is not running, the owner's banners (`banners.own`) are off or the tuner cannot be followed. The banner LG shows for OK stays LG's, Guide button included.

A camera the full view cannot start now says why, over the camera's stills, instead of leaving a black "Starting" screen: a start Scrypted refuses (a camera it reports offline, the plant room on 2026-11-04) is a note with "Try again", and is asked for again by itself after 3, 6 and 12 s and then every 30 s; a stream that drops after it played is asked for again the same way. A camera that never played (the Ring doorbell, which wakes on each start) is never asked again by itself, and the refusal of a start while another camera plays stops that session. The helper's log carries the reason a live session failed and how long a session with no picture lasted, the view follows a stream that changes size under the reader, and an unreachable stream reads "Scrypted's stream for this camera could not be reached".

The bars beside a picture that is not 16:9 (a portrait doorbell, a 4:3 camera) are filled with a blurred, dimmed copy of the camera's picture: in the full view beside the video window, in a still, and in a grid tile, which then shows the whole picture instead of its middle. The copy is made small (48 pixels on its longest side, blurred, scaled up by the compositor) from the picture the helper decodes at one eighth, asked for every 2 s while the video plays; nothing is decoded twice and the video plane is not touched. A 16:9 camera has none. `theme.cameras.fillBars` turns it off.

After Back on an app that is closed with its window (a web app under WAM such as Homebrew Channel, a native app such as Punktfunk that exits) the remote's arrow and OK keys work on Home at once, not after a turn of the wheel. The compositor now publishes what is in front when a window is destroyed, as it does when one is unmapped or minimized; Home was never told it was in front again, so it did not take the keys, and the app manager's foreground list kept the closed app.

The compositor serves LG's own keymap (`evdev:lgwebostv:us`, reduced to the remote's keys and the plain ones) instead of a hand-written one that named CH+, CH-, Back, Info and the colour keys and gave them no symbol: LG's Qt apps (Live TV, the HDMI inputs) took each of them for Qt key 0 and ignored it, so CH+ and CH- never changed the channel. `compositor/tools/gen-keymap.py` regenerates `server/keymap.xkb` from the set's xkb tables.

The Home weather card is planned for the size it has, at either text size: the reading, the next thing, the hours and the week take the room there is, side by side on a wide short card, and the sky behind them ends in no edge and is drawn in the theme's palette. Thunderstorms and snow now and then, one to three minutes apart, take over the whole card for a few seconds (lightning that lights its glass, snow that drifts across it); the sky holds where it is while something covers Home and comes back from there, and under reduced motion it does not move. A clear night, a partly cloudy or overcast sky and a windy one are drawn as one rectangle over the sky's box, not one for each star, cloud and streak: about 30 layers a frame where they were 75 to 160.

Home's weather (the card, the weather view and the screensaver) can come from a Home Assistant weather entity instead of the built-in source: Settings > Home & look > Home has a Weather source row and an entity picker, and the ZIP row shows for the built-in source. A failed read keeps the last reading, shown as stale; it never falls back to the built-in source. The radar centres on the place Home Assistant has for home.

The boot worker activates LumaTV's compositor even when the wake policy's preparation fails, with no landing app, instead of leaving the set on LG's compositor with the mount in place; a power-loss cold boot stopped at that preparation's timed-out `systemctl daemon-reload`. A standby activation that fails because the set was switched on meanwhile is tried once more as an active boot.

The Smart home card shows the shared Home Assistant things and the TV's cameras as raised glass items in small, wide and large sizes that scroll by whole rows, with the next row or item peeking behind a fade. OK enters the card, the arrows move between items, the focused item lifts as raised glass in both looks, and Back leaves; OK on a light or switch toggles it in the same frame and puts it back with a short reason when Home Assistant refuses; OK on a camera opens the full-screen viewer; OK on a sensor opens its history (a line chart for numbers, bands for on/off sensors, a list for text); a held OK on a colour or colour-temperature light opens a colour sheet with a hue ring, saturation, brightness, warmth, presets and effects; Menu on an item sets its size and place, kept per entity by the helper, and Home's layout editor has an Items button that opens the same menu. The Magic Remote's wheel scrolls the card under the pointer: the compositor now sends `wheelup` and `wheeldown`. The helper serves sensor history from Home Assistant's recorder (`GET /v1/onhome/history`) and sends colour and effect to lights.

The helper's weather prefetch thread checks for a stop every 50 ms instead of every 5 s, so a stop no longer leaves it to the process exit.

The native compositor executes LG idle timers, keeps screensavers above idle apps with the required application-lifecycle notifications, and wakes them through LG’s existing power service without forwarding the wake key into the app. LG playback policy remains authoritative.

Receiver settings use individually qualified controls and confirm changes from receiver readback, without changing main-volume behavior.
Receiver discovery declares its XML encoding so compatible Denon receivers return their reported capabilities.

Home Cameras opens the native grid and full-screen viewer. Home Assistant and Scrypted credential stores enforce owner-only directories and exclusive private temporary files before atomic replacement.

The bottom volume popup keeps its full shadow and antialiasing outside reported subtitle bounds through cue changes.

A reconnecting shell is no longer replayed one-shot topics (`homekey`, `show`, `luna`, `imekey`, `menu.open`, `confirm.ask`), which could open the switcher or a dialog unprompted.

A failed scan-out page setup frees its dumb buffer, framebuffer and GL objects, and a refused warm target is tried once instead of on every direct-scanout attempt.

Screen recording reads frames through pixel pack buffers a frame behind instead of stalling the loop on the GPU, with the alpha made opaque on the GPU.

Picture-mode labels capitalize Personalized without changing the native mode identifier.

The UI no longer rebuilds its state report for pointer motion that changes nothing, and re-reads the theme and layout files only when their size or time changed.

Home no longer re-serialises its layout and theme on every redraw to see whether the chrome changed, and the Quick panel lays its rows out again only when they change.
Partial LG picture replies retain the current controls; confirmed input, mode or range changes still invalidate stale values.
Picture-mode strips keep focused choices visible and align focus and pointer bounds with their rendered cells. OLED pixel brightness uses its own native settings context. Glass-strength changes update existing Settings controls without rebuilding unrelated switches on every key repeat.
Card focus outlines retain the rendered button geometry while their highlight fades, without lifting or enlarging the outline independently.
The status-bar gear opens Quick Settings. Home & look contains the native Wallpaper editor, preserving live preview and save-on-close without the redundant All settings link.
Glass type replaces the Home-specific label. Non-Rose theme wallpapers use curated dark/light shadow, midtone and highlight colors; Rose Pine retains the original wallpaper.
Home shows at most 60 dock tiles; a longer launch list no longer makes the dock card disappear.
A live camera feeder that stops reading ends its session and frees the video path instead of blocking it, and a session that fails to start no longer leaves later streams attached to it.
A button an app was told is down is released when the pointer hides, so a held press no longer sticks.
The UI's key socket finishes a partly written line before sending the next, so the UI never reads two lines spliced together.
An idle screen with no video claim or window does no per-frame work for the video-window topic.

The native compositor uses the Rust UI for all shell kinds, with stock LG Home
as the failure path. Obsolete project QML frontends and restyles are removed;
ownership-checked restoration removes previous overlays.
Boot activates the mounted native compositor; confirmed standby skips foreground-dependent preparation, while active wake intent and stock recovery remain guarded.

### Added
- Compact single-toast display replaces the previous toast and keeps transient LG messages out of notification history and unread counts.
- Volume displays original encoded-audio glyphs. PCM with Dolby Surround or DTS Neural:X processing also shows its processing brand, with an explicit PCM carrier label.
- Receiver volume preserves half-unit readings in the popup and Sound settings instead of rounding, with room for the decimal at both text sizes.
- Automatic compositor pacing selects 120 for foreground Marquee and restores the startup base elsewhere, with a manual override.

- Experimental native wake policy restores the previous foreground app on normal wake and power-on, retaining native explicit-destination priorities and bounded recovery in the existing boot worker. Rollback of an originally absent policy path sets the explicit stock path, with different setting metadata.
- Native wake trials handle bootd log truncation and Factory-setting precedence, retain failed configuration readback, and refuse unsafe defaults or changed setting ownership. Selector and fallback output retain the final app-ID character through LG’s native shell reader. Startup serializes policy reload, existing destination landing and final acceptance with fresh worker/activation tokens; native explicit choices and newer foregrounds remain protected. Early-start records accept LG’s space-padded timestamps without weakening freshness checks. First-launch inputcommon wrappers require corroborated native input/action records; an unproven newer action never revives older intent.
- Optional UDP syslog forwarding keeps up to 1 MiB of ordinary logs in RAM, with no
  flash fallback. Settings > System > About > Logging edits the destination.
- LumaTV's compositor is live on the set (persistent), with LG's compositor as the automatic
  fallback (hold Home about 1 s). The full device gate passed every blocking check: PlxNative's
  close 15 of 15, x1, the shell, standby and the fallback tests; the frame lines show only
  isolated 33 ms intervals and a few slow first frames.
- The Magic Remote pointer appears only when the wheel is turned; Settings > Remote & pointer >
  Show pointer switches back to LG's show-on-movement. (ae3c348 cc57205)
- Hardware planes behind switches: live page-layout switch (`ctl afbc`, `ctl pagealpha`),
  video-window claims for the Cameras live view, a picture-in-picture surface API, the
  OLED-care orbit as the primary plane's position (`--scanout-offset`) and `ctl pageprobe`.
- The GeForce NOW app ships inside the main package; `lumatv apply` updates it by build id.
- Screensaver rules per notification source: show over the saver, use its notification area,
  wake or hide. Sources include cameras, doorbells, timers, Home Assistant, ntfy and plugins.
- Offline display-register decoding and noise-aware comparisons with `tools/regdecode.py`.
- Compositor (not live yet): the frame loop and the Mali driver's submission threads run
  SCHED_FIFO; a buffer the driver is still warming is stood in for by the last frame; the idle
  tick follows the panel's refresh grid and the latch moves later by at most 1 ms per frame;
  the X1 probe pre-allocates its swapchain and stamps its gaps; a start-up trace and late-flip
  lines explain any gap the gate still sees.
- Compositor (not live yet): the Input key opens LumaTV's input picker on its press under
  LumaTV's shell (first frame 31 ms instead of 81); a 1 s hold still opens the Hub.
- Compositor (not live yet): the shell client no longer inherits the frame loop's real-time
  priority and starts off the loop thread; the system layer stays mapped and is drawn only
  while live, so a toast costs one frame; one late frame no longer shifts the pacer twice; the
  GL context asks for the GPU's realtime priority.
- Compositor (not live yet): the on-screen keyboard is placed by its window's input region, so
  it always opens at the bottom; before, maliit's full-screen window sometimes put it at the top.
- `cutover.sh enable` fails and clears its flag if LumaTV's compositor falls back during the
  enable; `lumatv revert` restarts LG's compositor when LumaTV's was live.
- GeForce NOW: the controller reader threads run at real-time priority off CPU 0 while a
  stream is in front (only the app's own reader threads, granted by the helper and undone when
  the stream ends); the stats line shows press latency, and `lumatv-gfn-latency` measures it.
- Settings › System › Support › Update gains "Block LG system updates" (the Homebrew Channel's
  own switch, with the live hosts state shown); while it is on, Check for Updates does nothing;
  `lumatv status` and `lumatv updateblock status` report the block.
- Input banners: the no-signal screen of an HDMI input follows mock 18 (plug glyph, input name,
  title, a line, and Inputs and Home buttons), and the Guide chip under the channel banner is a
  glass pill.
- `lumatv store on|off|status|probe`: LG's Content Store in the Lucent look (Manrope, a glass
  plate with a ring and ink on the item LG focuses, found by what the page computes),
  transitions capped at 180 ms; off by default; `off` and `revert` restore LG's store exactly.
- Live TV comes to the front under LumaTV's compositor: a window attached to a surface group
  (Live Dmost) is a member of its owner, not a card that takes the front, the keys and SAM's
  foreground.
- Settings: tabs sit on a tray, single tabs draw no bar, Delete/Reset/Forget use the danger
  style, and App Permissions shows each app's icon and a proper empty state.
- `venc/`: the TV's hardware H.264 encoder driven from LumaTV's own process (video tap into
  the encoder, zero copy), in small steps under a watchdog, with a TCP stream server; LG's V4L2
  M2M encoder node is never used (its mmap writes kernel memory).
- Built behind switches, off until each TV check passes:
  - App switcher: a second Home press (or Back from the top of Home) shows the running apps as
    live pictures with Quit and Quit all; the first Home press still acts at once
    (`remote.appSwitcher`).
  - Smooth transitions: apps grow out of their tile and go back into it, one app fades over
    another, and video apps arrive on a veil with no black frame (`motion.transitions`).
  - Overlay cards over any app (doorbell, timers, alarms, Home Assistant alerts, scores) in the
    top right, never in the bottom quarter, OK acts and Back dismisses (`overlays.enabled`).
  - OLED care: LumaTV's own screens drift one pixel every 30 s around a 3 px ring and an idle
    Home eases to 85% after 5 minutes (`oledcare.enabled`).
  - OLED care for apps, each its own switch in System › OLED care: a still app eases down and
    drifts a few pixels (`appDim`, `appShift`), and the bright parts of an app's picture that stay
    still for minutes dim to 0.8 with feathered edges (`boxDim`). A key, a real change or video
    in the hole puts the picture back at once; video is never dimmed or moved.
  - Panel refresh guard: test rounds wait until 15 min of standby have passed before waking a TV
    whose OLED refresh is due (`--force-wake` overrides); the helper's `panel` topic reports LG's
    refresh runs, `oledcare.refreshGuard` refuses an assistant's wake during a run, and System ›
    OLED care shows the last run.
  - Screenshots and screen recordings of what LumaTV composes, with a recording dot; video
    stays black (`capture.enabled`).
  - A 120 Hz refresh test mode for Home and menus (`--refresh 120`, `ctl refresh`).
- The volume bar rises to 184 px while an app is in front, clear of subtitles; on Home it stays
  at 64 px.
- LumaTV's own keyboard shows when a field activates, for apps that never ask for the panel.
- Quick panel docks at the right edge as in mock 10 (648 wide), with steppers beside their
  names and no LG Quick Settings button; Settings tabs and segments mark the chosen option in the
  accent; the Notification Centre head and times hold at 200% text.
- LG's Search app (`lumatv voice on`, off by default): field, keyword chips, genre cards, typed
  suggestions, mic hint and top row follow mock 09.
- Built behind switches, off until the TV check: recent apps on Back, Quick Access toasts,
  quick-panel choices and tile editing, the LumaTV startup cover, LG's launch splash and spinner
  in LumaTV's look, and an Always Ready off switch. Notification cards are opaque and name the
  HDMI port.
- Cameras through Home Assistant's LumaShow integration: event pop-ups (person, vehicle,
  animal, doorbell) in the top right over whatever plays, with a preview, OK to a full view and
  a grid of the shared cameras; the TV pairs as one more LumaShow device and holds no token. Off
  by default (`cameras.enabled`) until the TV check passes.
- Home's wallpaper can play as a looping HEVC clip on the TV's video plane under LumaTV's
  compositor (`lumatv wallpaper video`, default `gpu`): the GPU wallpaper stops drawing, Home's
  glass stays above it, and the GPU wallpaper returns at once on any player failure. The
  compositor clears video holes in LG's order.
- LumaTV's own on-screen keyboard, off by default (`lumatv keyboard luma`, back with
  `lumatv keyboard lg`): the shell client draws it and the compositor binds it to the field, so
  maliit no longer has to start; layouts follow the field (letters, e-mail, url, symbols, number
  pad), the D-pad wraps and repeats, the pointer works, and LG's keyboard stays the fallback.
- Compositor: malloc makes no mmap or trim on the frame path and the loop's memory is pinned;
  the gate reports the loop's wake-up latency and the kernel waits behind late frames and can run
  under synthetic background load; a crash bundle is shown in Settings › Support after a
  fallback; the idle tick runs 10 times a second instead of 60.
- `npuprobe/`: times a TFLite model on the CPU and through LG's NPU delegate; TV probe script.
- Cameras: the full view plays the camera live on the video plane, relayed by Home Assistant
  from its own go2rtc with sub-second latency (HLS as the fallback); no camera password reaches
  the TV (`cameras.live`, off by default).
- Settings lists: section heads grow with the text and read in the light theme; danger labels
  (Delete Device) and disabled-row text pass contrast at 100% and 200%. Segmented controls,
  status words, the AI access lock row and long page headers pass too: all 98 Settings scenes
  pass the layout audit in dark and light at both text sizes.
- Input banners: the pill, the INFO cards, the prompts and the no-signal key-help line keep
  the Lucent glass and ink when LG's restored input process holds its own style sheet: every
  patched file reads its values from LumaStyle.
- Settings: Bluetooth Speakers gains Sound Balance for two matching connected speakers and a
  Position row on each connected speaker's page (Left/Right or Front/Rear, as LG offers;
  asks before Left and Right swap). Every LG setting now has a LumaTV page or row.
- Light sync over Zigbee2MQTT: nothing is sent while Zigbee2MQTT updates a device over the
  air (and for 30 s after); a running stream ends and the lights go back as they were, then
  it resumes by itself. Late answers from the Zigbee network halve the rate (20, 10, 5 fps),
  then pause it for 60 s.
- Quick panel and input picker draw their content from one cached texture, so opening and
  closing over Home costs fewer draws per frame (101 to 72 batches).
- Compositor (not live yet): LumaTV's compositor routes the remote's gear, Input, app
  buttons, Quick Access digits, Mute held and Exit, and brings up the on-screen keyboard for
  text fields; a test session ends by itself after 15 minutes and LG's comes back. The Magic
  Remote's Home (evdev 773) is Home there too, and holding it now reaches the supervisor's
  escape to LG's compositor (its key-state buffer stopped short of code 773).
- Volume bar: the receiver's level shows as a whole number (no decimals or unit), and its
  audio format as a one-colour logo (Dolby Atmos, Dolby Audio, DTS:X, DTS) in the bar's ink;
  PCM, stereo and unknown formats show nothing.
- Volume and mute: a slim bar at the bottom centre is the only volume display, over Home,
  every app and every input; LG's popup is patched out of the shadow module (`lumatv revert`
  brings it back). It answers on the key before the receiver does, shows the Denon's level
  or the TV's own, the receiver's audio format (Dolby, DTS, PCM and the surround mode), and
  a slashed speaker while muted.
- Home Assistant on the TV: LumaShow's plugin runs through the helper as a user of its
  own, switched on and linked only by the owner's own commands (`plugin-consent`,
  `plugin-enable`, `ha-link`). Its cards fill the At-home lane, its tiles the quick panel,
  its notices the drawer, and its page is Settings > Home & look > Home Assistant. Locks,
  alarms and cameras are never touched from the TV; the placeholder chips are gone.
- Settings: minimal text on every page. A row shows its name and value; explanations sit
  behind one info mark, opened by holding OK. The rail shows one short fact per section,
  Remote & pointer has tabs, the Settings bar shows the link that is really up, and held
  Left/Right speeds up long sliders.
- Settings: native pages for nearly all of LG's Settings, on LG's own keys and value lists:
  Picture (every tab, White Balance, Fine Tune, Video Range, HDMI Signalling), Sound (Sound
  Out, Dolby Atmos, Equalizer, Bluetooth speakers, USB devices), Accessibility, Time & power,
  Wi-Fi and IP settings, the HDMI rows, Home Settings and screen saver rows, Support and
  privacy, Safety, Channels, Always Ready and OLED care. Live Plus asks before it turns on.
  What remains of LG's menus opens from a "More in LG settings" row. As in LG's Settings,
  the NEXTGEN TV rows show only on a TV with an ATSC 3.0 tuner.
- The gear tap and the Input key open LumaTV's quick panel (tall, docked at the left where
  LG's sat, sliding out of the edge) and input picker, on Home and over apps; LG's own
  stay one button away and take over whenever LumaTV cannot show its own. Both slide in
  110 ms and keep their rows still while sliding. The page dims whole instead of fading,
  the sheet slides without a fade, and each inputs refresh drops the previous subscription
  (eight were left open before, and the picker grew in memory at every opening). Closed
  panels stay in the scene off screen for 4 s and the gear's press joins the quick panel
  early, so opening and closing no longer rebuild Home's render list.
- Home widgets: Settings > Home & look > Home widgets (show, hide, size, order, reset), an
  on-TV layout editor (hold OK on a card), and Clock, Weather, News and At-home cards that
  use the room they get; `lumatv layout` writes the owner's layout file.
- Saver: art mode can draw its print on the TV's idle video decoder instead of the GPU
  (`screensaver.video`, off by default while the panel stays black in LG's Screen Saver
  state; on the set it cut Mali from 21.9 % to 1.9 %). The player is `lumatv-vplane`
  (`lumatv vplane install|start|stop|remove|status`). The shuffle order is kept across
  restarts, and the twelve-hour clock shows 12-hour time.
- Saver: while Home is in front LumaTV answers LG's idle question with no, so LG's Flutter
  saver never starts and LumaTV's clock or art saver is what the TV shows; a key, the
  pointer, standby or leaving Home ends it (`screensaver.own` off gives LG's saver back).
- Restyles of LG's own processes in the Lucent look: the input banners, Live TV's channel
  banner and INFO card, the no-signal screen, the banner position editor and the set-top
  box and input lock prompts (`lumatv inputcommon on|off`, which also sets LG's CRIU dump
  of the input app aside so it starts cold), and the on-screen keyboard's open and close
  motion (`lumatv keyboard on|off`). Both patches fail loudly when LG changes the code.
  LG's Search app can take the same look (`lumatv voice on|off`, off by default); it is a
  resident process SAM keeps alive through a close, so the switch ends it and the next open
  shows the chosen look. The on-screen keyboard's keys (caps, function keys, focus,
  candidates, number pad) take it too (`lumatv keys on|off`, off by default), which
  restarts LG's keyboard service and rolls back on any load error.
- GeForce NOW app (`org.nphil.lumatv.gfn`, its own ipk): OpenNOW's engine and core on the
  TV with the stream on the video plane through LG's NDL DirectMedia (4K120 HEVC Main10
  HDR10, low-delay game mode), controllers read from evdev with grab and rumble, and a
  Lucent UI (sign-in by device code, library with box art, launch, in-stream overlay, a
  Settings screen for tier, HDR, bitrate and stick dead zone). When NDL refuses Opus the
  feeder decodes the sound itself, and it registers with SAM so relaunch and close reach it.
- Settings and every custom screen: words are never cut, crammed, moved by focus or
  unreadable. The settings service's partial answers are read (OLED pixel brightness and
  Energy saving are live again; a key the TV lacks hides its row), focus lifts the plate
  only, cards and pills centre their text, lists scroll by whole rows, and tab bars scroll
  when labels do not fit. A layout and contrast audit at 100 % and 200 % text guards it.
- Helper: Bluetooth proxy for Home Assistant. The TV answers as an ESPHome Bluetooth
  proxy (passive scanning, raw advertisements, encrypted API, mDNS) fed by LG's bluetooth2
  `le/startScan`; off until the owner runs `lumatv-helper ble-link`, scans in windows of
  5-30 s with an equal or longer rest, and never while the panel is dark, Bluetooth audio
  is up or the adapter is off.
- Declutter group `autoinstall`: LG's silent app installs stopped (`option.appUpdateMode`
  manual, `support.automaticUpdate` off), the factory stubs LG's updater turns into full
  apps removed, and LG's not-installed country apps kept on the deleted list. Store
  installs and updates stay.
- Voice search: the mic key listens, Home Assistant's Assist pipeline turns the speech
  into text, and the text fills Search. Off until the owner links Home Assistant, chooses a
  microphone and switches it on; the helper's `voice-link` saves the address and token, and
  nothing the words say is run.
- LumaTV's own alert, input pop-up and PIN prompt over LG's notification view;
  toasts keep an app's own icon unless it is LG's generic file.
- Quick panel plugin tiles and an All settings button; the input picker draws
  its tiles and device icons from the TV's input list.
- Ambient light settings page, art-mode and logo options, and the screensaver:
  a drifting, dimming clock or a crossfade of six public-domain paintings, with
  no timers running while hidden.
- The notification drawer (bell on Home), plugin cards on Home, and weather,
  news and clock as first-party plugins on the plugin broker.
- The app library from the Apps tile (search, hide, rename, move, uninstall),
  search, the Live TV banner, and openers for the context menu, confirmation and
  on-screen remote.
- `tools/tokens.py web`: Lucent tokens as CSS for LumaTV's web apps.
- The UI engine draws into the compositor's scan-out pages (`--features ui`).
- The helper's `GET /v1/device` and device facts in every plugin welcome.
- The light-sync probe slot (`ambient/capture/tv_probe_slot.py`): LG's
  `vt_devmode` flag exists only while a capture runs.
- The card app (`org.nphil.lumatv.card`): a 64-bit app in its own card window,
  drawn with the Rust toolkit. SAM starts a 32-bit launcher that registers the
  app and passes SAM's relaunch and close on. It ships as an ipk inside the
  main one with its own 64-bit runtime (31 MB larger package). Under SAM's
  jail, whose `/dev` has only `dma_buf_unified` to allocate from, the heap shim
  takes the window buffers from that device.
- Hue Entertainment streaming as a second ambient output: `lumatv-helper
  hue-link` saves the bridge's keys privately with its certificate pinned, and
  the stream stops when the screen goes off.
- LumaTV's own banners over video (`LumaOverlay.qml`, switch `banners.own`,
  off by default), holding the gear key opens the notification drawer
  (`remote.gearHold`), number keys open dock tiles (`remote.numberKeys`), and
  the remote's app keys open the app chosen per key in Settings.
- Settings: Glass depth (Flat, Normal, Deep), a sleep timer on System and in
  the quick panel, and panel hours on OLED care.
- LG's input banners in the Lucent look (`lumatv inputcommon on`, off by
  default) and the on-screen keyboard's open and close in the theme's layer
  motion, by anchored patches that refuse when LG's code changes.
- Cutover safety for LumaTV's compositor: a firmware check against a list of
  verified builds, a watchdog that falls back to LG's compositor on a frozen or
  empty panel or an unsettled run, the hold-Home escape from the first moment of
  boot, and a gate that allows no gap over 20 ms.
- Declutter group `autoinstall` (profile `ads`): LG's silent app installs
  stopped at their two switches (`option.appUpdateMode` manual,
  `support.automaticUpdate` off), the factory stubs that LG's app updater turns
  into full apps in standby removed (DAZN came that way on 2026-10-25), and
  every not-installed id of LG's country list on SAM's deleted list so the
  wake-time sync adds nothing. The store's own installs and updates stay. Host
  tests run the tool against a made-up set (`DECLUTTER_ROOT`), and switching
  one group off re-applies the list edits of the others still on.
- Screensaver: the clock is dimmer, a camera pop-up no longer covers it, and Settings can choose per source (video, doorbell, timers, Home Assistant, ntfy, notices, plugins) whether it shows over the saver, inside it, wakes the TV or stays hidden. (RustSystem 9d7a15d..b34e5d6)
- Privacy: LG's ad, recognition and upload pieces are stubbed and masked first thing in the boot hook (about 13 to 14 s in), before pbs, the network and any LG server call; the menu says per item whether this boot's pass really beat LG's start. (b62e7b5 d4cfb30 8e89bc2)
- Settings is drawn by the Rust shell (opt in with --shell-rust settings): Privacy, Profiles, Home & look with the new During the screensaver page, System, Support and Picture; the remaining pages followed. (RustSettings 561eeb7 62848c0)
- Home moves to the Rust shell as the `home` kind (opt-in: `ctl shell rust +home`): wallpaper, status bar with the profile chip, cards, dock, library, search, layout editor, Who's watching?; the QML Home stays the fallback. (RustHome d2de289..dfda106)
- Tools: tools/regdecode.py names and diffs /proc/lg/fbdev/regdump captures against LG's OSD register headers, offline; docs/research/display-chip-direct.md maps the display chip and ranks hardware-plane wins. (1a41d27 f772573)
- Rust Home: notification drawer and unread badge, camera stills, and a scrolling library rail at larger text sizes. (af5e478 5332da4 adc25d8 c88ff3a)
- Gate: x1 keeps the raw strict result beside gap attribution; a missing or incomplete trace is inconclusive, never a pass. (ce83f61 2731f63)
- Rust Settings: Network, Join Network and IP Settings ported, with host renders and tests. (05bc9d4)
- Cameras app in the Rust shell: grid of live stills, full view with the live stream on the video plane (its video-window claim wired to the hardware-planes allocator), scrub strip with thumbnails and event marks, events/clips sheet and per-camera pop-up options page, behind `--shell-rust cameras` with the QML viewer as fallback. (5c2d800..b8a3d5b)
- The GeForce NOW app ships inside the main package and `lumatv apply` updates an installed copy by build id (`lumatv gfn install|remove|status`); the TV bundle builds with the Rust shell by default and installs it beside the compositor; the gate can repeat the app-close check (`--apps-repeat N`). (bd5a0c2 b65ef9a)
- Hardware planes: pages can switch between XR24, AR24 and AFBC while running (`ctl afbc`, `ctl pagealpha`), the shell claims a spare video window for the Cameras live view, and a picture-in-picture surface API is in; all off by default, with a TV-round checklist. (7853a04 02aeeae 3f9db0e 804a178)
- Settings (Rust shell): AI access (read and reduce only), Home Assistant and Cameras pages, which completes the port of every Settings page. (65ca46b 15ff0ce 4dc3556 0ed8d51)
- Cameras full view reads the compositor's video-window grant: granted-but-not-drawing shows stills instead of a black hole; a refused window leaves the stream on the video plane with a glyph beside the camera name. (7a09728)
- Gate: `tv_gate.py --rust-kinds` drives each Rust shell kind on the set (on, shown, first frame, frames, GL errors, off switch) and reports unbuilt kinds SKIPPED. (87364b4)
- Compositor: a direct frame may carry the OLED care's orbit as the primary plane's position (--scanout-offset, off by default) and `ctl pageprobe WxH SECONDS` shows a test picture of another size on the plane; display-layer research settles OSD0_1 as the 4K right-half reader and adds tools/layerdeep-tv.sh for the set-side checks. (76160d6 93f6e74 5c9dc80 a0284cd)
- Rust panels: the quick panel, input picker, notification drawer, context menu, confirm dialog, app switcher chrome (over the compositor's live pictures) and an on-screen keyboard for Settings' typed text are drawn by the Rust UI, per kind with `ctl shell rust +quick +picker +drawer +menu +confirm +switcher +entry`. (793549e..fca1e8f)
- System layer (Rust shell): capture mark, camera pop-up (stills) and overlay cards as kinds `capture`, `popup` and `cards`, a placed mute mark that drifts, and the pop-up layout editor (kind `layout`); the QML client leaves out what the Rust shell draws. (671bbb5 8f7c0cd 876346f 4e3a99c 958fa8d eee468e)
- Rust panels: the keyboard of apps' text fields (letters, e-mail, URL, symbols, number pads, enter keys, voice) is drawn by the Rust UI (`ctl shell rust +keyboard`); the Magic Remote pointer now reaches the Rust client; the quick panel's edit list keeps whole tile names at large text, the PIN pad shows its key glyphs, and a long pick card scrolls. (..1d1b8a8)
- The Rust UI draws the AI access prompt and the input banners (pill, channel bar, no-signal screen) as kinds `ai` and `banner`; the toast column follows its anchor and low-anchored cards stack upward. (0cddf37 a09ddfd 6478b3d 4f283ff fac28e1)
- The Rust Home draws the launch screen, Quick Access, the on-screen remote, the voice bar and the mini frame, asks the video-plane player for the moving wallpaper, opens Settings pages from Search, and opens the wallpaper popover from the gear. (03a160c bf68332 d8badbd 6489eb8)
- Notification drawer (Rust): the quick panel's width and place, notifications grouped by source with repeats folded into a count (OK opens a group, each group has its own Clear), and the panel grows out of the bell and back into it. (532a0bb)
- Display lab (Settings > Picture > Expert): a guided A/B check of the display chip's sharpener, hardware dimming and the cut-out window, driven with the remote; writes go only through the helper's hard list with read-back, a journal, a 6 s dead-man and restore on every way out. The wheel press (key 1199) is OK; the 1198 keep-alive is ignored. (3ff3b31 37fc2bb cf9f383 8380f3d)
- Display lab: Medium sharpness and a Medium/Strong comparison added; the dimming steps dropped (the firmware owns that register); a look the TV does not take says "Couldn't apply" instead of showing two identical pictures. (c306da0)
- Rust UI: grid-fitted text (FreeType-style autohint via skrifa, grey antialiasing) behind `text.gridFit`, off by default, with a Display lab "Text" step to compare on the TV; LumaShow's `ui` crate is vendored in rustui/lumashow-ui with a default-off glyph-source hook.
- Gear: holding the gear opens LumaTV's Settings (Remote & pointer › Hold gear: Settings, Notifications or Nothing); three taps no longer open LG's hidden support menu. Its items moved into Settings: About this TV, Auto power sync, No signal image, LG logo, AV reset (confirm), Auto Tuning, and Privacy › Allow LG Remote Service (off; launches blocked unless the owner allows them). (9f84f989, 27b9a68a, 8305a761, d9dc613a)
- Settings › Remote & pointer › Buttons: every remote button (app buttons, colours, channel, List, More) can open an app or input, go Home, open the quick panel, Settings or notifications, mute, turn the picture off, do nothing, or act as another button; LG Input Hook's list is imported once, so the app can be removed. (8c69fd98)
- Input picker: each tile shows what is on that input: a live picture for the input in front and the last picture with its age for the others (small JPEGs kept on the TV, nothing black or protected kept); Settings › Inputs & devices › Show input previews (on) turns it off and deletes them. (9358d70c, 2501ef63, a7ee35a5)
- Compositor log: a client that destroyed a surface is followed by one "close trace" line (its commits, frame callbacks, buffer releases and destroys, in ms from its first destroy). (7c7cb446)
- Weather view: a Radar page that plays NEXRAD frames for the last 2 h and HRRR forecast frames for the next 6 h (marked FORECAST) over a base map, and a Globe page with NASA rain and cloud. (7ae0391c, 4b2c1272)
- App icons: LumaTV, Card, Frame, GeForce NOW and Marquee each get their own colour and glyph instead of the shared dark tile; Frame gains an extraLargeIcon. (1ced7b41)
- Smart home on Home: the lights, switches, scenes, thermostats, covers and sensors Home Assistant shares with the TV appear as live tiles on a Smart home card, with OK to switch or run them and a sheet for brightness, colour temperature, speed, set point and position; locks, alarms, cameras and doors are never operated from the TV. (5afc7e41)
- Smart home locks: OK locks from anywhere; unlocking is only the person at the remote (a confirm, then a token only the shell holds); every other route refuses unlock/open, and every attempt is journalled. (c7683837, 9222ef6d)
- OLED care: the screensaver and an idle Home dim through the panel's own OLED pixel brightness (Settings › System › OLED care › Dim with the panel, on), journaled and restored on every way out, never during video or HDR; GPU dim remains the fallback. The compositor now exits cleanly on SIGTERM/SIGINT. (1355351a, a58d66f2, 425a8e71)
- Cameras: a Scrypted event pops up a card with the live camera in a hardware video window (on Home and over idle apps; stills at 8 a second over a playing video), one live camera at a time. Over a playing app the pop-up uses the second hardware video window (SUB0): the sub pipeline opens under the front app's id, because LG's AV connector forces any pipeline owned by com.webos.app.home onto MAIN. Pop-ups ask the bridge for the camera's low stream (<=1280x720@30, else <=1920x1088@20) and cameras without one fall back to the CPU texture; with Home in front the pop-up uses the CPU texture, so a 25 fps camera no longer re-times the panel to 100 Hz. `lumatv feeder install` sets up the feeder; test events via POST /v1/cameras/event. (b79dd141, df56b311, f5227463, 0f207d4c, 7cf6befc, bc641553, 58ea12ae, ca633c8d, 4307d7d3, ea61f3df, TV round 25 b992cb2f)
- Cameras: the full view is an app of its own: OK from a card or tile brings it forward with the camera's native stream on the main window, and Back returns to the app; over a playing app it opens on SUB0 and pauses the app's video (resumed on Back only if it was playing), the app keeping MAIN; previews pick their quality per path (live up to 1080p30 on Home, stills over a playing app). (92aad301, 0a26df49, dc03f982, 8b025405)
- Camera pictures play over any app: where no video window can carry one (an app's video, a 4K120 game, no window free) the pop-up and picture-in-picture are decoded by the feeder on the CPU and drawn by the compositor; the foreground list of LG's Multi View is an experiment switch (`ctl vwin fg`). (cbdcf424…32f699f4)
- Home: the weather card has a moving sky, says what is next and shows the coming hours; OK opens a weather view with Now (reading, hours, ten days), This week, a full-screen radar with floating controls and Details tiles with NWS alerts, fetched ahead in the background. (cd09bd9a, 219ac6e4, 740048bf)

### Changed

- Device gate: with Rust kinds on, the shell and keys checks read the Rust client's panels, keys and
  saver (`tv-rustjson.py --merge-rust`), and the Home check starts its D-pad walk on the status bar.
- Display chip: the mixer's hole 0 opens the video plane through the UI (hole register `0xCC48029C` value 3; `x` in
  1920-wide UI units, `y`, `w` and `h` in panel pixels), measured over a playing video with
  `tools/holetest-tv.sh`; the Display lab's window registers opened a quarter-size window at the right edge, and the
  notes carry the values for the centred one.
- Privacy: tracking, ad and uploader programs are stubbed and masked first in the boot hook;
  each menu row distinguishes this boot's result from an older pass.
- Volume: the mute mark stays in the top corners (hopping between four places against
  burn-in) instead of the lower middle, clear of subtitles and the status bar. The
  receiver's "Dolby Atmos - DD+" reads as "Dolby Atmos", and "Dolby Digital+" no longer
  reads as "Dolby Digital". Over Home and its saver the mark hops along the status bar's
  row instead, clear of the clock and weather cards. A mute that was on before a
  compositor restart shows its mark at once.
- `lumatv preload on` keeps only Netflix, the Home stub and the HDMI input apps
  on LG's preload list: LG loads every enabled entry whenever memory allows, so
  Live TV, LG Channels, the voice app, Miracast, YouTube, the browser and Prime
  Video (30-70 MB each) are switched off. The HDMI inputs stay ready so a switch
  to the PC is instant. The live policy is accepted only while the screen is on;
  in standby the helper's next screen-on applies it.
- Settings places initial focus when a page is entered, after service values
  have arrived, rather than selecting an unavailable page's last link during
  construction. The remote page describes the 650 ms Home escape.
- Receiver readings show only while the helper is up, the topic is fresh and
  its stamp is under six seconds old, through one gate for the volume display,
  the quick-panel tile and the receiver page. Polls that change nothing move
  the stamp without raising an event, so they do not wake Home's long poll.
- Settings rows write LG's own keys and values, rows LG marks inactive are
  dimmed, and deep links open the LG screen they name.
- The compositor takes direct scan-out while LumaTV's UI shows nothing over a
  full-screen window, the UI app's socket wakes the event loop, the frame latch
  learns the GPU's finish from the in-fence, and a covered card is minimized and
  returns on fullscreen.
- The helper takes the receiver's volume, mute, input and power over one held
  telnet connection, so changes reach the volume display as the receiver makes
  them; the HTTP status read is a fallback while telnet is down.
- The colour reader polls 10 times a second with an integer NEON reduce
  (output bit-identical, about 1.9 M instructions a poll down to 15 k).
- Compositor: foreground pushes leave the frame path, a frame is held while a
  driver buffer's first GPU job runs, texture frees are spread over flips, a
  system layer can sit on the overlay plane above a directly scanned-out
  window, the pacer follows the panel's measured refresh, each input device has
  its own `wl_seat`, and a keyboard made after focus is entered at once.
- The 64-bit card app binds every `wl_seat`, so the remote's keys reach it under
  LG's compositor, which sends a key on the pressing device's seat only.
- Boot: a set that boots into standby no longer gives LG's Home back, the
  preload policy waits for the screen, the compositor restart comes right after
  boot-bind so Home is up sooner, a set configured to start on its last input
  keeps it, and the logo windows keep a stamped record in `logo-events`.
- The compositor starts with `QT_QPA_UPDATE_IDLE_TIME=0`, removing Qt's fixed
  5 ms wait before each update; dropped animation frames fell from 8-9 % to
  3.4-4 % on a D-pad sweep and from 46-67 % to 2.5-4 % opening Quick Settings.
- Home's wallpaper motion and clock hands step on one shared tick (default
  10 a second) instead of separate timers, and the second hand steps without
  its overshoot animation, so idle Home no longer presents an uneven stream of
  frames with a periodic hitch.
- The project is renamed LumaTV. Every name (display name, app id, data dir,
  QML module directory, tool and boot-hook names) comes from `brand.json`;
  the build fills the `{{displayName}}`, `{{shortId}}`, `{{appId}}`, `{{dataDir}}`
  and `{{qmlModule}}` placeholders in the staged copy and names the ipk, the
  frame app and the installed files from it. The app id is now
  `org.nphil.lumatv`, the data dir `/var/lib/lumatv`, the tool `tools/lumatv`
  and the boot hook `50-lumatv`.
- The first verb run by the new tool on a set that has the LumaGlass layout
  moves `/var/lib/lumaglass` to `/var/lib/lumatv`, points the compositor env
  file, the early-boot hook, the init.d link, the configd key filter and the
  Quick Settings entry at it, and removes the apps `org.nphil.lumaglass` and
  `org.nphil.lumaglass.frame`. Revert and off work on a set that has only the
  old layout.
- `repo.json` lists no package until the first LumaTV release regenerates it.
  Its `brand.json` `repo` entry (`nphil/lumatv`) names the GitHub repository
  that release URLs point at.
- LumaHome is built when the compositor starts, not at the first visit to
  Home, so its heartbeat and a load error are visible at once. The Home
  surface's opacity is set to 0 or 1 outright: Qt 5.12's `Binding` left LG's
  Home at 0 when LumaHome stepped aside.
- Revert, the boot fallbacks and a failed apply remove the Home stub before
  the compositor restarts. `apply` leaves Home's assets bound under it.
- After a compositor restart with the Home stub mounted, the Home launch waits
  for the new WebAppMgr: at boot the old one closed 0.5 s after the launch,
  taking the stub with it, and the panel stayed black. A black panel on an
  Active set at boot is no longer taken for a boot into standby, so the launch
  is repeated. The guard gives LG's Home back for a missing module only after
  3 s, since a process read between fork and exec shows no module.
- `theme.json` is the one token source: colour roles for both materials in
  Lucent's names, type roles, radii, spacing, focus, state washes, motion and
  the font, in the shipped `payload/theme/theme.json`. Home merges the user's
  file over it key by key (the shipped files are staged as `theme.default.json`
  and `layout.default.json`, replacing the literal defaults in the QML), and
  `lumatv apply` cuts the user's files down to what differs from the shipped
  copy, so what was never changed follows an update. `radius` and `tileRadius`
  became `radii.card` and `radii.tile`; a material's `scrim` list became
  `wallScrim`, `scrim` now being the modal scrim colour.
- `tools/tokens.py` replaces `palette.py` and resolves the same tokens for the
  consumers that are not the compositor's QML: the web CSS (`--lu-*` as in
  Lucent's tokens.css, plus the Sandstone variables, generated per app), the
  settings-sheet palette Quick Settings is patched with (byte-identical to
  before) and `theme/Tokens.js`, which QML in other processes imports by file
  URL. `lumatv.css` carries no colour of its own.
- Manrope is the one typeface: four static faces (400, 500, 600, 700) cut from
  the pinned variable font by `generators/gen-fonts.py`, rendering identically
  to the faces they replace, loaded from `theme.font.files`. The web theme and
  Quick Settings use it (Quick Settings' tile titles are drawn at 0.9 of LG's
  size, Manrope being wider); Inter is gone from the package (1.7 MB).
- Home's key filter fails open and pairs presses with releases. A key is taken
  only while Home is in front, LumaHome's heartbeat is under 3 s old and its
  handler takes it; an error anywhere in the filter or the handler passes the
  key to LG untouched and logs one line per 5 s. A release goes where its press
  went, so a held OK that opens an app leaves no stray release for it. Unit
  tests: `bun test tests/`.
- OK acts on release. Held 700 ms (`motion.holdMs`) it picks a dock tile up;
  anywhere else a long press now acts like a short one. A held OK and a
  picked-up tile are cleared when Home is hidden or shown.
- Focus rest: the highlight follows each key press at once, while lift, scale,
  shadow depth and the name pill start only after the focus has rested 150 ms
  (`motion.restMs`) and drop at once when it leaves; the dim of unfocused cards
  and the dock's accent glow follow the highlight. A D-pad sweep draws one
  frame per key press: 150-157 frames and 1195-1271 ms of GPU in a 5.2 s
  sweep, against 220-224 frames and about 1770 ms.
- Gate: kwait names the loop thread and, when the flips are on time, the client's reaction behind x1 gaps; x1 A/B switches --x1-rt and --x1-callbacks; round 17's x1 failures read as the client's own wake-ups, not a compositor regression. (X1Regress 1d93bf0 ff44c89)
- Compositor: the Rust UI is found and started through the private loader as the compositor itself is, a kind switched on at runtime connects, the UI's helper requests carry the host port and client header, the QML volume bar steps aside when the Rust `osd` kind is on, and the Rust Home is no longer treated as covered when no app is in front. (ead2a6e 28f6d8b)
- Compositor: the Rust UI's shader programs are linked once on a thread of their own and cached, so enabling a Rust kind at run time no longer stalls the loop (the supervisor had fallen back on two missed beats); `ctl status` reports the longest loop pass (`stats.passUsMax`). (023cca6 b39557a db122f7)
- Round 18 (750bd99): Rust shell kinds run on the set (six start defects fixed during the round); not go-live: PlxNative still crashes on close in 12 of 15 passes.
- Rust shell: a focused row's plate keeps its rounded ends in Settings, the quick panel, the drawer and the Home library (list viewports clip to the window plus the focus lift's reach); Home's library clip no longer scrolls with the cells and shows two whole rows at 200 % text; the host lint fails a focused plate that any ancestor clip cuts. (c65415b)
- Gate: shell readings skip the Rust client's own `wants` (the quick-app check had read it since the Rust shell switch); the callbacks line counts commit-sent callbacks; `tv_gate.py --frames-clients`. (34118b6 514b059)
- LG's system-update block is laid by the early boot step, about 14 s in and before the network, whenever Block LG system updates is on, so a cold or instant boot no longer raises LG's "update now?" prompt; the Push promotions switch also stops LG's IoT client (`iot-client`) from being launched by the service hub. (a9af833 7cc1f01)
- Rust UI sharpness: dock icons are sampled without mipmaps, text layers sit on whole pixels (a lint catches any that don't), and a focused tile keeps its icon at the lifted size instead of enlarging a small copy. (99bf49e 82de04f 7bfb50f)
- Compositor: lginput2's Input Manager handshake (LG's /IM_MQ_WEBOS queue) is answered, so a Magic Remote that reconnects after sleeping works at once instead of after 4 s, its first press is no longer lost, and lginput2 leaks no descriptors; key 1199 is the remote's cursor-off, not a press; Settings > Remote & pointer > Show pointer: Wheel only or Like LG. (0486007 f7b4610 4163c65)
- Rust Home: top-row names sit above their tiles and every name pill stays inside the dock, including under a row's end tile; app launch and return use the tile transition with no black frame; Uninstall asks first; a held OK opens the tile's options without launching; Settings > Home & look > Card glass: Clear (the classic translucent look, default) or Frosted. (6955074..bb0aa19)
- Compositor: pages are AR24 with per-pixel alpha by default, so video shows through LumaTV's layer (with XR24 every video hole was opaque black); a toast or panel over video redraws only its own area and the compositor goes back to zero frames when it closes; the gate checks that video is visible (`tv_gate.py --video-apps`). (476c041f c5c4e22b 56527c6c)
- Home: the profile chip's avatar is a disc concentric in the pill's left cap (it was a rounded square that stuck out past the curve); the chip is sized to the name's measured width and the avatar letter is centred in the ink that reads on its colour. (4b3425c8)
- Home: the status bar's right-end buttons sit concentric with the pill's right cap. (96acfdcd)
- Home: covered by an app, the Rust Home stops its clock and news updates, so idle video composes no frames for it.
- Overlays over a playing video: Home no longer draws behind the app (its clock hand and news slide cost a composed frame a second, and its layers were redrawn under every overlay frame); overlay frames now cost 1.8–5.7 ms (worst 8 ms, was 26 ms) with 0 dropped animation frames. `ctl refresh` counts dropped animation frames (`motion`) and the video check judges overlays by them and by the frames the shell itself draws. (f2a0f166, e07c561e, e57ff71f, 320e1c9e)
- Settings: "Allow LG Remote Service" is a status row (Blocked/Allowed) whose allow step asks once, styled as danger. (4af74546)
- Toasts rest at the bottom centre, 54 px above the bottom edge, above the volume bar while it is up, and rise in from the foot; the input popup keeps the top right. (f95ba57c)
- Input picker: the focus plate is concentric with its tile, a reopened picker lights one tile, and the tiles are one row of equal height. (572ff6da, ca05a22e)
- Input picker: the sound line follows the audio service and names the receiver from HDMI-CEC ("Sound: Denon AVR-S760H (HDMI ARC)"). (ca004d2d)
- Toasts: with an app in front they rest just above the subtitle band (16 px above y 905). (d95ff0b2)
- Volume bar: bottom padding halved (32 px over Home, 92 px over an app). (0e886f5b)
- The helper runs under a supervisor that restarts it after any crash or signal (only `lumatv helper stop` and `revert` end it); `apply` always leaves it running and waits out a recovery of LG's Home instead of rolling back; the shell draws status glyphs and weather pictures from built-in copies, keeps the last profile on the chip and shows "Reconnecting…" on the weather card while the helper is away. (75fe94d0, c05150c9)
- OLED care: an idle Rust Home dims through the panel (the care now sees the Rust shell's Home), and panel-dim calls name the picture mode and input only. (ca3ef23e)
- Home: app icons are resampled once, with Lanczos, to the exact pixels they are drawn in, and the lifted tile sits on whole pixels, so the dock's icons are as sharp as LG's Home; Rust text is grid-fitted by default (`text.gridFit`), same face and weights. (0189b390)
- Gate: a set that was persistent ends persistent. (eb5c3a84)
- Settings: a row takes its focus plate only while focused, so long pages (Inputs & devices) draw every row on a full Home; `ctl shell show toast` raises a LumaTV toast for tests. (6b4add12, 2aebe853)
- Camera pop-up and notification cards sit in the top-right corner, 32 px from the edges (was 64 and 134); the pop-up can be moved in Settings › Home & look › Layout of pop-ups, and its live video follows it. (1e715ee6)
- Video windows: a window that is not full screen is asked for in the UI's own pixels, which videooutputd scales to the panel (it was asked for in panel pixels, twice as large and off-screen for a corner window); a video that stays put after two placements is left alone. Fixes the camera pop-up box, the full view's re-place storm and the art saver's video size. (21a560e3)
- Frames: Home's wallpaper stands still and its weather rests under Settings and panels, and Settings skips its fade at 100 Hz or more (wallpaper steps redrew the whole screen three times each, 13-16 ms of GPU a frame at 120 Hz); the frame gate reads the compositor's own thread and keeps each cycle's ring. (8642b179, 9e100ea4, 85ac5a6d)
- Idle Home no longer redraws most of the screen a few times a second (the engine ignores a restyle or pose that says what is already so); Home's wallpaper and weather rest while anything is over Home and for 2 s after a key; the frame gate judges each window by the refresh the panel ran at. (b421f486)
- Settings at 120 Hz: sheets hide Home's cards, dock and status bar once faded in, and a fast rail walk builds only the page it rests on (a Settings frame drew 150-190 layers; the refresh fits about 80); the frame gate counts drops from the compositor's own ring. (807b87e8, 5a4d3f65, 89507fcb)
- Engine keeps Home as one picture under panels and copies what a page still owes from the last drawn page, so a full-screen change is one frame of drawing (host, most layers per frame at 120 Hz: quick 112 -> 36, picker 98 -> 11, settings-scroll 175 -> 68); toast burst limit 300 ms. Off switches LUMATV_FLOOR=0, LUMATV_PAGE_COPY=0. (f14f87dd, 4b95e031, a988b80a)

### Fixed

- The recovery gate waits for the actual recovery lock, requires every requested result and checks the supervisor's 10-second Home hold as the stock LG escape.

- Picture-mode arrows and selection use LG's current context, native mode choices and confirmed readback; stale per-mode controls remain disabled during the switch.
- The screensaver can display over idle apps after LG approves its existing timeout, retaining native playback protections; wake input is kept out of the controls underneath.
- Silk lighting controls remain effective with wallpaper motion off, and repaint without requiring text layers.
- Interrupted maintenance blocks boot activation and configuration migration while preserving status reads and human emergency stop commands.
- Rust Home applies every wallpaper control live, including independent warp, lighting and colour grading.
  The graded original also supplies clear glass; held Home updates without restarting.
- Home search and Rust text entries use the custom Lucent keyboard, with address and number layouts,
  Unicode cursor editing, intact long values, fully masked passwords and TV-readable key contrast.
- The Rust compositor requests standby and wake from LG’s power service on a fresh Power press. Held repeats do not reverse an in-progress power change.

- /var no longer fills from the shell's own logs: the compositor gives the Rust and QML shell clients a pipe it copies into a log
  capped at 1 MiB (one `.old` generation), cuts lines at 4 KiB and shrinks a larger file an earlier build left to its tail; its own
  `compositor.log` is emptied past 8 MiB; a failing surface apply is logged once, not every frame. `shell-rust.log` had reached
  180 MiB of the 966 MiB partition, whose LG cleanup empties unprotected files at 98 %.
- `lumatv apply` refuses, before changing anything, unless the copies it really writes leave a tenth of /var (64 MiB at least) and
  of its inodes free; an apply that writes nothing new is not held to it. `sm.log` and `capture.log` are bounded while the
  supervisor and the colour reader run (256 KiB), not only when they start.
- Rust shell: Home gets no key, OK or pointer sample while any kind above it owns input (Settings, the
  apps' keyboard, the panels, the Cameras viewer, the layout editor, the alerts); before, D-pad and OK
  under an open Settings also moved Home's dock and launched its app. One order of owners
  (`Shell::system_wants`) decides it, and an OK release whose press Home never saw is no OK. (5e4fafd 3f8efad)
- Compositor: the Home key is told to the Rust shell whenever its Home is drawn, so a second press opens the
  app switcher (nothing is focused under the Rust Home, which the offer used to need). The switcher's card
  for YouTube is its icon and name like the other video-plane apps, not a black rectangle, and the mute
  mark keeps to the left corners while the quick panel, the picker or the drawer is up.
- Compositor: an app's frame callbacks go out with the commit that carried them (`ctl callbacks
  clients commit|early|landing`, default `commit`), so LG SDL's present never waits at window
  teardown. PlxNative closes cleanly 15 of 15 on the set (12 of 15 crashed with the callbacks at
  the draw); the focus plate of a focused row keeps its rounded ends in Rust Settings and the
  quick panel.
- Screensaver: a dimmer clock and no automatic camera video popup over an active saver.
- Gate: new PlxNative crash reports fail app-close checks even when SAM reports a clean exit;
  X1 traces distinguish display timing from the test client's scheduling delay.
- Compositor: YouTube and PlxNative run under LumaTV's compositor. Every seat now offers touch
  with the keyboard and pointer and sends no `wl_seat.name`, as LG's compositor does: Cobalt
  (YouTube) never initialises its touch proxy and destroyed it when a seat had no touch (SIGSEGV
  32 ms after it connected), and LG's libwayland-client calls a listener entry a client left
  empty instead of aborting. The `wl_starfish_pointer` and `wl_starfish_output` globals are
  always offered: LG's SDL (PlxNative, Apple TV, Prime Video) sends the cursor standby timer to
  the pointer global at its bind, when its window goes fullscreen and at every pointer enter,
  and PlxNative died in `SetMRCUTimer` without it (Apple TV and Prime Video set the timer hint
  to -1, which skips the call). `wl_webos_seat.info` names each seat by its input device as LG
  does, `wl_output` sends no `scale` (LG never does), and the gate launches YouTube and PlxNative
  (`gate.sh apps`: foreground within 5 s, alive at 10 s, closed cleanly).
- Compositor: PlxNative closes without crashing. A destroyed surface's frame callbacks (pending,
  committed, in flight) are destroyed with it and never answered, as LG's compositor does:
  answering them made PlxNative's libwayland-client send requests on freed proxies at close
  (SIGSEGV in 6 of 8 closes after YouTube). The cursor standby timer is kept per client. A
  `set_state` asking for the state a window already has gets no answer, as under LG's
  compositor: LG's browser, which NVIDIA's GeForce NOW opens, asked for fullscreen again 0.3 s
  after each answer and took the front back from Home.
- Compositor: an input device that goes away or a luna bridge closed at the other end is taken
  out of the loop instead of holding it at 100% of a core; the ring counts passes and what woke
  them, `ctl status` reports what clients left behind (`held`), and a bridge line split across
  reads is read whole.
- Gate: `gate.sh apps` also launches Home over the browser GeForce NOW opens, which must keep the
  front, and the Netflix check's fresh start reads SAM's list as `luna-send` prints it, so a
  running Netflix is closed first as intended.
- Shell at 120 Hz: the quick panel, input picker and the dock's row scroll step once per rendered
  frame (`kit/FrameMotion`). The basic render loop has no animation driver, so every QML
  animation stepped on Qt's 16 ms timer and slides ran at 60 steps a second at 120 Hz.
- Transitions: a late frame is a gap over 20 ms between two moving frames (a veil waiting for
  its video no longer counts), a veil whose card never gets a hole ends at its 1.5 s cap, layers
  below a video hole are no longer composited, buffer frees wait while a card moves, and each
  late frame is journaled with the loop's timings (`ctl transitions` `lateLog`).
- Video wallpaper: the placement is no longer refused by videooutputd (a plain exported window
  carries its original input, as LG's crop does); videooutputd's answers are journaled and
  `tools/vplane_wall.py probe --video` reads LG's VIDEO capture. The plane shows the clip about
  7% darker than the GPU wallpaper in Filmmaker mode (the plane's picture processing).
- Frame gate: surfaces for Settings, the Apps library, Home's rows, the app switcher, smooth
  transitions and both keyboards; `tv_gate.py` runs them all by default and the quick set with
  `--frames-quick`. The Settings, Apps library and launch surfaces run on the owner's Home
  layout; the apps check reads SAM's list and exit status through the log rotation; other apps'
  QML errors no longer fail a surface. Gate runs no longer write an explicit wallpaper-motion
  false back as true.
- Saver vote: a refused tvpower subscription is cancelled instead of leaking (the compositor held
  26 to 141 of them), the shell's luna calls and cancels reach the compositor in order, and the
  gate reports the vote when the saver does not start.
- OLED care: an app is still when its picture is. Apps that redraw the same frame every few
  seconds (LG's browser, PlxNative) now engage box dim and app dim/shift; the box dim's sample
  no longer stalls the loop.
- Panel refresh guard: `getPanelUsageTime` is asked with `{"subscribe":false}`, the only form
  the TV accepts.
- Volume bar: a held key moves the shown level at a steady, gently rising pace and the helper
  sets the Denon to that level, so the display and receiver agree during and after a hold.
- GeForce NOW app: Play no longer fails with "different account context" (the launch carries the
  account's scope), the header shows the live membership tier, and Settings has a Sign out row.
- Compositor: direct scan-out of a sole full-screen client buffer behind `--scanout direct` /
  `ctl scanout` (off by default), falling back to composition in the same frame.
- Compositor: the shell may call the Homebrew Channel's `getConfiguration` and `setConfiguration`
  (and nothing else of that service, which also runs commands as root), so Settings > System >
  Support > Update can read and change "Block LG system updates" instead of showing "Homebrew
  Channel: not allowed by the compositor" (not compiled or installed yet).
- Perf gate: a `voice-focus` surface walks focus in LG's Search app; `gpu-ui-impact.py` reads
  the set's one-line Mali counters; the Round 19 slot sends no key when Live TV does not come
  to the front (OK on Home's focused tile had opened GeForce NOW).
- Compositor: landed flips are handled first in each loop pass, so a frame callback no longer
  waits behind a draw; a window made or named before its first buffer draws no frame; the
  first commit with the mode is non-blocking; a refresh skipped with nothing due is no longer
  counted as missed; the watchdog's fallback reason comes from the child's exit status.
- Video-plane saver: the player's window is double-buffered and repaints a buffer only after
  the compositor releases it, so no half-painted frame (a veil without its caption) can show.
- Home: a read of `theme.json` that landed while Home was writing it reset the theme on
  screen and dropped earlier choices from the next save; such a read is now ignored.
- Settings: Just Scan is read and written per input, as LG's Settings does, and App
  Permissions asks LG's permission service the way LG does.
- GeForce NOW app: started by SAM with an empty environment, it now finds the compositor,
  its core and engine, and logs to `/tmp/lumatv-gfn/feeder.log`; the core is told the
  engine's path and the settings one at a time, so the streamer is found; its data goes to
  a directory the TV's jail lets it write.
- Netflix failed with tvq-pb-101 after a compositor restart taken while an HDMI input was in
  front: the input's audio decoder port stayed open. `lumatv` now ends the input apps through
  SAM before it restarts the compositor, and `lumatv inputs release` frees a port left open.
- Volume bar: it measures its words as drawn, so the audio format is no longer cut off.
- Video-plane saver: the player's role carries every name LG's media library registers, and
  the supervisor hands it the compositor's runtime directory.
- Hardware JPEG: PmLog is loaded before LG's photo library; the helper's picture route
  decodes on the block (4K to 1080p in 33 ms).
- Luna calls from the compositor QML work on the set: `LS` lives in `WebOSCompositorBase`, not
  `WebOSServices`, and eleven files that imported only the latter failed with "LS is not defined"
  (the Settings launch, the notification log, the app list). The offline host now exports `LS`
  from `WebOSCompositorBase` only, and a test fails when a file uses `LS` without the import.
- `tests/qmlhost/compile_all.py` compiles every QML file of the surface with the set's import
  layout; `tools/build-ipk.sh` stops on any syntax, type or import error, so a surface that
  cannot build never reaches the TV.
- A restart from standby no longer hands LG's Home back. The Home stub guard treats a missing
  heartbeat with the panel off as not yet and checks again from the first screen-on; a stopped
  beat on a set that is on is still a fault. The boot apply no longer waits 140 s on the preload
  manager (it holds `setPreloadPolicy` while the screen is off; the helper sends the policy at
  the first screen-on) nor 30 s for pixels on a panel that stays off.
- The ipk now ships the tools `systemui on` and `webglass on` call:
  `tokens.py`, `systemui.py` and `systemui_patch.py`.
- The "auto" light or dark glass choice read a canvas that stayed empty on
  this firmware, so it always chose dark. It now reads the wallpaper.
- A plugin could be cut off when the helper stopped without its Shutdown message: the connection
  ended on the stopping flag before Shutdown was queued, and was closed before the queue was
  written. The outbox byte count could also wrap when the writer took a frame before it was counted.
- Camera pop-ups: a replacing pop-up card no longer drops its new window (cameras.live carries the card's purpose); pop-ups are on again. (ea61f3df, TV round 25 b992cb2f)
- Compositor: apps get their frame callbacks when their frame is drawn, as under LG's compositor; PlxNative no longer crashes when closed while animating. (AppCompat 112d9cc)
- Rust UI: opens a new helper connection after each answer (the helper closes them), so AI access, the screensaver rules, the receiver and the quick panel no longer read "not answering"; dock icons skip empty icon fields; "At home" shows the Home Assistant state from the right topic; profile names clear their avatars; the Settings bar shows only the way out. (9b6f72e 87f212c d2427c3 6bff4a6)
- Tests: load-sensitive compositor tests wait on the journal or the server thread instead of fixed windows; FrameMotion.qml imports its own module (Lu was undefined on the set); stale expectations follow the current panel, saver and motion values. (..ff4d977)
- Compositor: an app's frame callbacks go out with the commit that carried them (`ctl callbacks clients commit|early|landing`, default commit), so LG SDL's present never waits at window teardown; PlxNative closes cleanly 15 of 15 on the set (12 of 15 crashed with callbacks at the draw). (f2e4b5d)
- Display lab: the window step uses the measured hole (centred over the video, one setting instead of two). (bb7a491b)
- Settings: every switch says what ON means in plain words and flips in place with a toast (Privacy: Block …, Allow …, Keep …); Prime Video ads is a status with one plain question and the helper retires the old AmazOff app itself; "Held settings" is now "LG privacy settings kept off" and explains itself. (a8086db7, 40055f68, 30a8c7a9)
- Quick panel (QML): the focused row's plate is no longer cut by the list's edge. (30bdedca)
- Camera video no longer leaves the panel at 100 Hz (main-window decoder runs as a direct video; the frame-rate watcher returns with free run and also runs when a camera stream ends); Back from the Cameras full view raises the app instead of relaunching it, so YouTube resumes. (888dc431)

### Added

- The component kit, `payload/compositor/lumatv/kit/`: the token layer `Lu`
  (a QML singleton fed by LumaHome), `LuText`, `LuRow`, `LuToggle`,
  `LuSlider`, `LuButton`, `LuSegmented`, `LuChip`, `LuHalo` (the dock's accent
  glow, now shared) and `FocusLift`. Every component follows the focus rule
  and Nitin's cue: no line under the focused item. `theme set
  '{"kitGallery":true}'` shows them all on one sheet (Back closes it).
- Tests: `bun test tests/` (key filter, saved-first cache, tint, kit) and
  `python3 -m unittest discover -s tests -p 'test_*.py'` (tokens, theme file).
- Home's weather and news cards draw what the native helper serves (`kit/Helper.qml`:
  one state read, then a long poll, so the cards fetch nothing themselves) and, until
  the helper has answered, the document it saved last time in
  `/var/lib/lumatv/cache/weather.json` and `news.json`. A reading is never drawn after
  6 hours (or when stamped over 5 minutes in the future) and an older reading never
  replaces a newer one. The ZIP, units and news edition are the helper's settings
  (`base.weather`, `base.news`) instead of keys in `theme.json`.
- `lumatv helper start|stop|status`: the native helper is staged under
  `/var/lib/lumatv/bin` (an update cannot overwrite a running executable) and started
  by every apply and boot, stopped by revert. The ipk carries `helper/dist/lumatv-helper`
  and the build refuses to run without it.
- `lumatv preload on|off|status` keeps only Netflix and Prime Video warm: YouTube, LG
  Channels and the browser are dropped from the preload list in configd and in the running
  preload manager, LG's list is saved once and restored by `off` and `revert`, and the
  helper sends the policy again at every switch-on, which webOS 10 needs. Measured on the
  set: no change in free memory or Home-return gaps, as it closes nothing that is running
  (it changes what a cold start preloads), so it ships off.
- `lumatv logo on|off|status` replaces LG's power-on and power-off logos with LumaTV's:
  windows for `BootLogo` and `MasterBrand` that load one of three animations each
  (`theme.json` `logo.on`, `logo.off`, default 1; stills in `docs/mocks/logo`). The
  power-off window answers `tvpowerd` once, whatever happens, so a missing or broken logo
  never holds a power-off.
- The startup warm-up draws every text style, image and shader component the surfaces use
  once, hidden, after Home has presented, so a first open compiles and rasterises nothing;
  `theme.json` `warmup` switches it off.
- `docs/research/perf/gate.py` is the per-surface frame gate (p90 render under 3 ms over all
  the surface's animated frames, no frame over 20 ms inside a running animation, first frame
  within 50 ms, open by 180 ms, RSS flat over the cycles, no QML error in the log) and
  `startup.py` and `preload_ab.py` are the A/B drivers; the gate holds LG's compositor to its
  measured floor of 17 % late frames and LumaTV's own to none.
- `tests/qmlhost` loads a compositor surface on the workstation (PyQt5 on Xvfb) with stand-ins
  for LG's modules and a fake helper: load errors, screenshots, scripted window life cycles.
- `lumatv compositor on|off|status` and the boot worker's `compositor-boot` put LumaTV's own
  compositor over LG's `surface-manager` when the bundle is installed and enabled, check that
  LG's binary is the one the bundle was installed against, and fall back to LG's compositor
  by revert, by `off` or by the supervisor. While it is live, the Home stub's guard does not
  read LumaHome's heartbeat, apply does not restart the compositor, and nothing restarts it
  while a Home recovery holds `/tmp/lumatv-recover.lock`.
- `lumatv notifications on|off|status` points the compositor's notification view
  (toasts, alerts, input popups, the PIN prompt) at a copy of LG's own tree that is
  made and patched on the set: Manrope, the toast in the theme's colours, and the
  live shadow layer of each toast, alert and button turned off. LG's data layer and
  item contract are untouched, so a notification of any kind arrives as before; a
  stage or a compositor that refuses the file leaves LG's view in place, and revert
  puts LG's view back.
- `lumatv surfaces` lists every switch (Home, Quick Settings, the settings theme,
  notifications, logos, helper, preload, compositor) with whether it is on, read
  from the flag or state its own verb uses, and the way back to LG's version.
- The gate has entries for LG's own toast and alert (`gate.py --surfaces
  toast,alert`), opened by a luna call, as the baseline the rebuilt ones must beat.
- The notification view's toast is LumaTV's own (`payload/notification/Toast.qml`, laid over LG's
  tree when `notifications on` stages it): a glass pill at the top right under the status bar with
  an icon tile, a title over a dimmer subtitle, and an accent link, where LG draws a grey bar at the
  bottom. The alert is LG's, centred over the palette's scrim and in the palette's colours, its buttons
  a lighter glass with a light edge when focused; LG's red focus colour is the accent.
- LumaTV's Settings (`Settings.qml`, `settings/`) is a layer of Home, opened from the gear's popover
  ("All settings"), with Home's widgets and bar stepping aside while it is up. A rail of sections, each
  with a line on its current value, and a page: Home & look (dynamic tint, appearance, clock, wallpaper
  motion: the theme's own knobs, written to the user's `theme.json`) and AI access (listener, pairing,
  assistants, what each may do, recent activity, lock-out). The last rail row opens LG's Settings app.
- The AI prompt (`AiPrompt.qml`) draws the helper's `ai.prompt` over Home and keeps the remote's
  direction, OK and Back keys from everything behind it. It has no button and calls nothing: the helper
  reads the answer from the physical remote's input device itself. The AI page only ever asks; whatever
  gives an assistant more waits for that answer, and giving less (off, pause, remove, a lower level,
  lock-out) is done at once.
- `kit/Helper.qml` follows the `ai` and `ai.prompt` topics, sends DELETE with the same headers as POST
  and returns the document of 202 and 409 answers.
- The offline host's fake helper models the `/v1/ai` routes (a prompt opens for what gives more and is
  answered only through the test's own door), and the host parks the pointer in the corner, so a
  hover cannot move a test's focus.
- `lumatv revert` and `apply` no longer restart SAM or `homelaunchpoints` when they put back the icon
  edits of an older version: the files are restored and the launcher reads them at its next start.
  SAM is never restarted; a test fails if any shell tool in `tools/` restarts, stops or kills it.
- Wallpaper tint: LumaHome samples the wallpaper at 32x18, cuts each channel
  into 8 levels, skips near-black pixels and takes the most common bin; a
  newer wallpaper cancels a sample still running. The result is kept in
  `theme/tint.json`. A dock tile with no plate colour glows in the tint's
  accent (`accent: "wallpaper"` does so for every tile and for the web menus
  that `tokens.py` themes), and `tint.mix` moves the focused glass toward it.
- `lumatv homestub on|off|confirm|status` retires LG's Flutter Home behind a
  web stub bound over its directory (`payload/homestub`), so LumaHome is the
  only Home. The stub is one WebAppMgr renderer at 32 MB resident against the
  Flutter process's 72-80 MB. SAM is made to read it with `blockSystemApp` and
  `releaseBlockSystemApp`, never restarted, and the block list is
  byte-identical afterwards; LG's process is stopped; Home's assets bind stays
  under the stub for the way back. `status` reports it.
- `homestub on` starts a 120 s trial that reverts itself unless `confirm`
  or OK on a toast in LumaHome arrives. Only a confirmed switch is kept in
  `config.json` and mounted at boot, by the boot worker's first act, ahead of
  anything that could start LG's Home; a boot after one that never finished
  skips it.
- A guard process (`homestub-watch`, 0.05 % of a core) gives LG's Home back
  about 6 s after LumaHome's once-a-second heartbeat stops, at once when the
  compositor restarts without the LumaTV module or LumaHome fails to load, and
  when Home is held for 650 ms anywhere, until the next apply or reboot. Two
  faults in a row switch the stub off. The 650 ms hold also cancels LG's own
  2.5 s Home hold (Screen Zoom). The heartbeat, mode, escape and confirm files
  go through LG's synchronous `TextFile` type: `XMLHttpRequest` PUTs twice
  reached the file 5 s late with the timer on time.
- `lumatv systemui on|off|status` runs Quick Settings from a copy of LG's
  QML tree under `/var/lib/lumatv/systemui`, by pointing the panel's entry
  in the configd object `com.webos.surfacemanager.systemUIManager` at it.
  Nothing is written to `/usr`, and `off` restores the stock path in one
  configd write. The copy is rebuilt whenever the stock tree's fingerprint
  moves, so a firmware update cannot leave old QML running against new
  libraries.
- `payload/systemui/QuickSettings/Component/CommonBoxShadow.qml` replaces LG's
  drop shadow, which rendered every shadowed item into an offscreen texture and
  blurred it in two passes on each repaint, with kernels the call sites size up
  to 51 samples. The replacement evaluates the shadow analytically from the
  signed distance to a rounded box: one pass, no texture read, and no repaint
  when the item it sits behind animates.
- The settings menus wear the LumaTV material. Quick Settings is a floating
  sheet, inset from the screen edges and rounded on every corner, with glass
  tiles and header buttons; focus lifts a surface rather than inverting it to a
  light fill. `tools/systemui_patch.py` applies this to the staged copy, and
  fails loudly on a missing anchor so a firmware update cannot half-patch it.
- `lumatv webglass on|off|status` gives the same treatment to the two web
  settings surfaces, Settings and Notification Centre. WebAppMgr injects
  `webOSUserScripts/userScript.js` from an app's own directory, so each app
  gets an overlay mount whose upper layer holds just that script, the
  stylesheet and the font - no copy of a 23MB bundle, and unmounting restores
  the stock app exactly.
- `tools/tokens.py` derives the menu palette from `theme.json`, so the menus are
  tinted by the wallpaper and theme in use. A contrast guard darkens or
  lightens the derived sheet until its body text clears 7:1 against it, which
  is what keeps a pale theme from producing an unreadable menu.
- Quick Settings stays built between opens, the way the volume OSD does.
  Stock rebuilds the whole panel from 165 QML files on every press: 420ms from
  the key to the open transition, which then waits another 180ms and runs
  stretched under the build, fully open at 860ms. A close the panel makes
  itself (back, the settings key again) now stands it down to the view
  container's `background` state instead of exiting, which keeps the
  lifecycle at launch, so the next press relaunches the same instance: open
  transition 10ms after the launch, fully open at 170ms. A close from outside
  (Home, power, another app) still exits as stock, because the manager
  refuses to relaunch an app whose last event was a close; the first press
  after one is a normal cold open. Compositor RSS is flat across 40 relaunches.
- `/var/lib/lumatv/env.extra` passes extra variables to the compositor,
  one `KEY=VALUE` per line, for tuning and measurement. Only
  `QT_QPA_UPDATE_IDLE_TIME`, `QML_FORCE_DISK_CACHE`, `QSG_*` and `QV4_*` keys
  with plain values are copied into its env file; anything else is ignored.
  `revert` and the boot fail-safe delete the file, so an experiment does not
  outlive a compositor that failed to start with it.

### Changed

- LumaHome is built once and kept. It was destroyed whenever an app came to
  the front and rebuilt on every return to Home, which froze the panel for one
  frame of 187-320 ms and then 3-6 more of 43-116 ms; a return now shows at
  most two frames of 57-87 ms. The kept copy holds about 52 MB of compositor
  memory while an app is in front.
- While Home is hidden its clock, theme check, news and weather stop; showing
  it again ticks at once and refreshes feeds older than their interval.
- `apply` relaunches Home when the restart leaves only a background (preload)
  instance of it, which had left the panel black after a wake.
- The key filter is written to configd only when the chain would change.
  Each write makes the compositor reload every filter and rerun LG's init(),
  which in Game mode opens the Game Dashboard.
- The frame probe reports pacing rather than a rate: worst interval and missed
  60Hz deadlines per second, plus one line per gap over 20 ms. A single dropped
  frame is invisible in a per-second average.
- The compositor keeps its compiled QML between starts: `QML_FORCE_DISK_CACHE=1`
  in its env file overrides LG's `QML_DISABLE_DISK_CACHE=1`, which cut
  restart-to-Home from 5.8 s to 4.6-5.2 s. The cache
  (`/home/root/.cache/surface-manager/qmlcache`) is cleared whenever the
  staged compositor set changes, and at revert.
- `apply` restarts the compositor when its env file changes, not only when
  its QML does; the file is read only at start.

## [0.4.0] - 2026-09-15

### Changed

- The Home screen is drawn by the compositor. `payload/compositor/lumaglass`
  (LumaHome.qml, status bar, widget cards, dock) renders the wallpaper,
  glass chrome, clock, Home Assistant, news and weather widgets and the app
  dock on top of the stock Home, which stays resident underneath as an
  invisible placeholder. Cards, tiles and the status bar are single shader
  quads that sample one cached blur of the wallpaper, so nothing runs per
  frame while idle and focus and layer changes animate at 60 fps.
- Navigation has two layers: the dock (default) and the widgets. Up from
  the top dock row or Back moves to the cards; Up from a top card reaches
  the status bar; Down from a bottom card returns to the dock. Back from
  the widget layer is left to Home. The Magic Remote pointer focuses by
  hover.
- Remote keys reach the layer through `payload/keyfilter/lumaglass.js`,
  registered by the tool in configd's `com.webos.surfacemanager.keyFilters`
  (picked up live, no restart). A shadowed `controllers/StarfishKeyFilter
  .qml` is never loaded on this firmware: module types resolve to
  `/usr/lib/qt5/qml` whatever `QML2_IMPORT_PATH` says, only relative-file
  references from an already-shadowed view follow the shadow.
- Theme and layout live in `/var/lib/lumaglass/theme/{theme.json,
  layout.json}` and reload live within 2 s of a change. Layout is a column
  grid with explicit row heights (the reference pins 222/238/392 px);
  every element, the dock included, is a widget entry with col/row/span/
  rows. Widget types resolve to a built-in, a QML file in the theme
  directory, or an installed pack under `/var/lib/lumaglass/widgets/
  <packId>/pack.json`. Theme files the user has edited are never
  overwritten by an update; untouched ones follow the payload.
- Tile plates are derived in memory from each icon's edges (full-canvas
  artwork gets a plate of its own edge colour drawn edge to edge, floating
  artwork sits inset on a plate in its dominant hue); `theme.tiles.plates`
  and `theme.tiles.icons` override per app id. The per-app appinfo/icon
  rewrite and its `sam` restarts are gone; `apply` restores any files it
  had touched.
- Dock tiles can be rearranged: hold OK (or press-and-hold with the pointer)
  on a tile to pick it up, Left/Right/Up/Down swap it with the neighbour
  (which slides across), OK drops it and Back puts it back. The order is
  written through `homelaunchpoints/moveLaunchPoint`, the list stock Home
  reads, so it persists and both homes agree. LG's Apps tile is unmovable.
- The profile button shows the LG account (nickname, initial and avatar
  colour from `accountmanager/getLoginUserData`) and opens a popover with
  the account and a "Manage LG account" row that launches the LG Account
  app. Popovers take Up/Down/OK, and Back closes them.
- The wallpaper is alive: the still image is drawn through a slow domain
  warp (two sine fields, a few pixels of drift, the warp also lighting the
  waves for depth), evaluated per vertex on a 48x27 mesh so the fragment is
  one texture read, ticked at 30 fps by a timer rather than the animation
  clock. `theme.wallpaperMotion` sets amplitude, speed, depth, fps or turns
  it off; `motion.reduced` disables it. The glass blur stays baked from the
  still image so nothing above changes.
- Wallpaper motion is adjustable in two places: a Wallpaper panel in the
  companion app (`lumaglass theme get|set` behind it) and a popover under
  the gear on Home, where Left/Right change amount, speed, depth, wave size,
  detail and frame rate with the widgets and dock faded out so the wallpaper
  is seen bare; Back saves to theme.json. Other popovers dim the page behind
  them by 30% (22% on the light material).
- Wallpaper look toggles, all free per frame: vignette and specular
  (per-vertex, with the wave lighting), bloom (a screen blend of the
  already-baked blur, fetched per vertex), saturation and contrast (baked
  once into a graded copy of the wallpaper that the live pass, the still
  path and the glass blur all read). Measured 58-60 fps with everything on.
- Wallpaper grain is 0.4% (was 1%): with the TPDF dither that still breaks
  banding on the dark gradients without reading as texture.
- Mini apps. OK on a widget card hands it the keys (the edge brightens);
  in the news card Left/Right step through stories (the slideshow holds for
  30 s after a manual step) and OK opens the article: a glass frame grows
  out of the card to a centred 1520x860 window, shows a spinner, and the
  article renders inside it. Back shrinks the frame back into the card.
  Web content is rendered by a second, overlay-type web app
  (`org.nphil.lumaglass.frame`, transparent, composited above Home) so
  Chromium's work never touches the compositor's frame budget; it embeds
  the page in an iframe where the site allows framing and otherwise builds
  a reader view (headline, hero image, body) from the fetched HTML, since
  news sites send `x-frame-options: deny`. Up/Down scroll. The frame app
  ships as an ipk inside the payload and `apply` installs it through
  appInstallService when its version changes. Any HTML5 app URL can be
  opened the same way.
- The news card cross-fades between stories (hero images mixed in the
  card's own shader, text dipping out and in) instead of cutting.
- Frame budget: a sustained animation with the full layout and the live
  wallpaper measures 60 fps. Card and tile quads shade only the shadow term
  outside their rect, use tighter margins and mediump colour math, the
  scrim is folded into the wallpaper pass, and the covered stock Home
  surface is skipped at opacity 0.
- The clock has an analog style (face drawn once, hands as rotation
  transforms, ticking second hand, weekday/date/week strip beside it) next
  to the digital one; `theme.clock.style` selects it.
- Tile focus is depth only (lift, scale, deeper shadow, rim, sheen); `theme.focus.tileGlow` and `theme.focus.ambient` bring the accent halo and dock wash back.
- Side safe margin is 64 px (was 96); the dock centres its tile grid and
  shows the bottom fade only when it scrolls.

### Fixed

- Back closes the notifications popover and, from the dock, moves to the
  widgets. The key filter is registered first in configd's list: the stock
  `handleSystemKeys` answers Back with NotAccepted while Home is up, which
  ends the chain before a later entry.
- `apply` no longer restarts the compositor on every run: the staged Home
  QML tree is hashed by paths relative to the tree, so `luma.next` and
  `luma` compare equal when their contents do.
- `apply` restarts the compositor when the QML, wallpaper or key-filter
  script changed. It only restarted a compositor that lacked the shadow
  module, so a set with the mod already live kept running the previous
  QML until the next boot.

## [0.3.6] - 2026-09-14

### Changed

- The cause given in 0.3.5 for the `webos-sddp` crash is corrected. It does
  not crash "on the first wake on this firmware"; it segfaults in
  `SDDPSetDevice` whenever it reads the interface list and finds a
  point-to-point interface with the multicast flag - the Tailscale `tun` on
  the reference set. With `tailscaled` stopped it starts and stays up; with
  the tunnel present it dies within 3s of starting. It only looked like a
  wake crash because at boot it starts before Tailscale's hook creates the
  tunnel and re-reads interfaces on the first wake. A stock set has no such
  interface. The toggle's behaviour is unchanged; README, the handoff and
  the code comments now say why.

## [0.3.5] - 2026-09-14

### Fixed

- The set now stays in active standby after power-off, so a later power-on
  is instant with the mod already on screen. It never did before: every
  power-off was a hidden reboot, because the crash report the compositor
  restart provokes (inputcommon, `QFontDatabase::removeAllApplicationFonts`)
  was never actually removed. `disarm_restart_crashes` read the names back
  from `ls`, which word-split them on spaces and printed the 0x02 bytes rdxd
  uses in place of `/` as `?`; `rm -f` on those names was a no-op that still
  counted as a success, so "disarmed 9" meant nothing. faultmanager then
  answered the suspend request with `rebootToSuspend`, and tvpowerd rebooted
  the set ~6s after it had entered active standby. The sweep now uses
  pathname expansion, which returns the raw bytes, and runs a second time
  once Home is back on the panel, since the crash lands ~3s after the
  restart and can miss the first pass.

  Measured: three power-off / wake cycles of 150s each with no reboot,
  uptime carrying across, and the same compositor still running.

### Added

- An "Instant on" toggle in the app, `standby warm|cold` in the CLI. Warm
  turns Quick Start+ on and `enableSDDP` off, remembering the previous SDDP
  value; cold turns Quick Start+ off and restores it. The tradeoff is the
  user's: warm means an instant power-on with the mod already up, at the cost
  of higher standby draw and no Control4 discovery; cold is the lowest
  standby draw with a ~35s boot at every power-on. `enableSDDP` matters
  because `webos-sddp` crashes on the first wake from active standby on this
  firmware, and its crash report arms the same reboot at the next power-off.
  `status` reports the live mode as `standby`: `warm`, `cold`, or `system`
  (Quick Start+ on with SDDP still enabled - the stock state, which is not
  instant-on in practice).

## [0.3.4] - 2026-09-14

### Changed

- The mod now reaches the screen at boot+33s instead of boot+55-60s, and the
  boot no longer shows stock Home before switching. Two changes get there.

  The apply used to run from Homebrew Channel's `init.d` run-parts at ~33s,
  by which time Home has long since painted. It now triggers at ~12-14s from
  a PATH shim in front of `grep` for `kdump.service`, which starts at 14.2s,
  reads an `EnvironmentFile` under `/var`, and on a set without `crashkernel`
  on the kernel command line is a no-op that exits 0. The shim always execs
  the real grep, so it cannot stop that unit, and run-parts stays as the net
  in case the early apply fails.

  The restart path also slept 14s before asking for Home and 8s after.
  Measured, asking for Home immediately still put pixels on the panel at
  +12s, so both sleeps are gone. Readiness is now taken from the panel: a
  captured frame is 835 bytes while it is still blank and over 79000 once
  Home is composited, whereas the Home process, `NL_HOME_SHOWN` and
  `getForegroundAppInfo` all go true about 8s before anything is drawn.

  Restarting the compositor that early also provokes none of the stock-app
  segfaults a later restart does, so there are no crash reports to disarm.

### Fixed

- The cause of the compositor's first start ignoring the override, withdrawn
  as unexplained in 0.3.3, is that `/var` does not show the writable ext4
  subtree until `mount-readwrite.service` relocates it at 12.96s.
  `surface-manager-daemon` starts at 2.63s, so `/var/systemd/system/env` is
  not a path that exists yet and the optional read is a silent no-op - the
  file's atime is untouched across a boot, and LG's own env files for
  `ls-hubd`, `configd`, `memchute`, `tvpowerd`, `bootd` and `sam` are equally
  inert that early. One compositor restart per boot is therefore structural,
  and 13s is the floor for anything this mod can do.

  Baking the mod into the hibernation image the set resumes from
  (`snapshot resume=/dev/mmcblk0p54`) was tried and does not work: the image
  is captured at ~15s, before the 13s floor plus a compositor restart can
  complete, so it always captures the stock compositor.

- The late hook no longer applies a second time on top of the early one. It
  stands down while an early worker is running or has succeeded, and only
  takes over if that worker died with the boot still incomplete.

## [0.3.3] - 2026-09-14

### Fixed

- A boot could leave the modded Home layout with the stock compositor: no
  wallpaper, no clock, weather or news. `apply` only restarted the compositor
  when the panel already reported Active, and on a boot where the panel had not
  finished waking it skipped the restart and nothing retried, so the set ran the
  whole session on stock QML. The restart now happens whenever the running
  compositor lacks the shadow module, whatever the panel is doing; a restart
  while the panel is dark is invisible, never restarting is not

### Changed

- The claim that the compositor picks the override up on its first start is
  withdrawn. Measured across consecutive boots it takes the global
  `DefaultEnvironment` from `/etc/systemd/system.conf.d/30-webos-global.conf`
  instead of the unit's `EnvironmentFile`, although the same file applies to
  every later restart, and `var.mount` completes at 1.946s while
  `surface-manager-daemon` does not start until 2.591s - so the file was
  readable. Cause not established, and nothing depends on it any more. One
  restart per boot remains the norm; what keeps power-off immediate is clearing
  the crash reports that restart produces, not avoiding the restart

## [0.3.2] - 2026-09-14

### Fixed

- A power cut while the shadow compositor module was being written left the TV
  with a black screen on the next boot. `/var` is ext4 `data=ordered`, so the
  directory entries were committed and the file contents were not: the module
  had all 318 files present holding 212KB instead of 2030741 bytes. The
  compositor started on it, resolved nothing and presented nothing, and because
  it was running and healthy no liveness check noticed. `build_shadow` now
  syncs the contents to disk before the rename publishes them
- Shadow integrity is checked against a fingerprint of the whole tree, not just
  the one file we inject. The truncated files were never looked at, so the
  damaged module was reported as current
- `boot-bind` restarts the compositor after repairing a module the compositor
  had already loaded. Rebuilding on disk does nothing for a process that read
  the bad copy at startup

## [0.3.1] - 2026-09-14

### Fixed

- The firmware-staleness guard never fired. `stock_module_fp` used
  `find -printf`, which busybox 1.35 does not implement, and the failure was
  silent: the pipeline hashed empty input, so every fingerprint compared equal
  to every other and a replaced compositor module would have gone unnoticed.
  It now fingerprints the recursive listing

## [0.3.0] - 2026-09-14

### Changed

- The compositor no longer gets its QML from a bind mount over `/usr`. A full
  shadow copy of the `WebOSCompositor` module lives in `/var/lib/lumaglass/qml`
  with the modded file swapped in, and `QML2_IMPORT_PATH` points at it through
  `/var/systemd/system/env/surface-manager.env`, an optional environment file
  the compositor's own unit already reads. The compositor therefore starts on
  the modded QML at boot+2s. Only Home's assets are still bound

### Fixed

- Cold boot no longer shows stock Home for ~25s before the mod appears, and no
  longer restarts the compositor. A restart was previously unavoidable: the
  compositor reads QML once at startup, it starts at boot+2s, and Homebrew
  Channel's hooks cannot run before boot+20s
- Power-off is immediate again. A compositor restart makes LG's igallery
  preview segfault in `QFontDatabase::removeAllApplicationFonts` - reproducible
  on stock firmware with no mod present - and faultmanager then reports the
  crash with recovery `rebootToSuspend`, so tvpowerd answered the next power
  press with a full reboot into standby instead of switching off. Not
  restarting the compositor avoids the crash; when an interactive apply does
  have to restart it, the reports that restart produces are removed

### Added

- `boot-bind` rebuilds the shadow module when the stock one changes, so a
  firmware update cannot leave stale QML bound to new libraries, and drops the
  environment override entirely if the rebuild fails or if it finds no
  compositor running - a persistent override could otherwise repeat a failure
  on every boot
- `status` reports `live`, whether the running compositor actually has the mod,
  separately from `applied`

## [0.2.4] - 2026-09-14

### Fixed

- The boot hook no longer forces the panel on. `apply` calls `turnOnScreen`
  before relaunching Home because a compositor restart can leave the panel
  blanked; on the boot path that turned a set back on after a crash-recovery
  reboot-to-suspend. The hook now marks itself as the boot path and the panel
  is left to whatever the system decided

## [0.2.3] - 2026-09-14

### Fixed

- 0.2.2 could leave the compositor on stock QML under the modded layout: a
  black Home with only the sidebar and dock. It judged whether the compositor
  predated the binds by `/proc/<pid>`'s mtime, which on this kernel is only the
  time the `/proc` entry was last instantiated, not the process start. The
  decision now uses the kernel's own record (`/proc/<pid>/stat` field 22), in
  seconds since boot, and the bind time is recorded the same way and scoped to
  the boot id, so it cannot be confused by an unsynchronised wall clock or a
  record left by a previous boot
- The shader-failure check is anchored on a log line count taken before the
  restart again, never a timestamp: the log spans boots and its early lines
  carry an unsynchronised clock

### Changed

- 0.2.2 claimed cold boot no longer restarts the compositor. That was wrong,
  and the measurement behind it was the same bogus timestamp. The compositor
  starts at boot+2 s and Homebrew Channel's hooks run at boot+20 s, and `/etc`
  is a read-only overlay with no way to order a unit ahead of it, so a cold
  boot always takes exactly one restart. `boot-bind` stays: it makes that
  restart happen as early as the hook allows, and any later compositor start
  picks the modded QML up on its own

## [0.2.2] - 2026-09-14

### Changed

- Cold boot no longer restarts the compositor. The compositor starts about two
  seconds after Homebrew Channel's hooks, and a full apply spent ~5 s staging
  before its binds landed, so it read stock QML and had to be restarted: a
  fifteen-second black screen on every boot. The boot hook now binds the
  previous boot's verified set first, in well under a second, so the compositor
  loads the modded QML on its own first start
- `apply` is idempotent. A staged set identical to what is already live is left
  mounted rather than drained and re-bound, and the compositor is judged against
  the time that content actually went live. A no-op apply now takes about a
  second and makes no restart
- `fps` goes through `apply`. The inline version bound both QML paths, which
  are one inode, and stacked two mounts

### Added

- `boot-bind` and `boot-ok` verbs for the boot hook. `boot-bind` only mounts a
  set that a full apply has verified on this firmware, and skips itself once
  after a boot that never reported ok

## [0.2.1] - 2026-09-14

### Fixed

- Boot hook no longer holds Homebrew Channel's failsafe window open. `startup.sh`
  arms a failsafe flag, runs `run-parts`, then clears the flag ten seconds later;
  applying inline took around 45 seconds, so a set powered off in that window came
  back in failsafe mode with every root customization disabled. The hook now
  returns immediately and applies in a detached child
- `apply` only restarts the compositor when it has to. If the compositor started
  after the binds went live it already loaded the modded QML, and if the panel is
  not active the binds are left staged for its next start. Both cases previously
  cost a needless restart, one of them on the boot path
- `apply` and `revert` take a lock. A detached boot apply can now overlap a user
  launching the app, and two concurrent runs could leave the wrong number of
  mounts live

## [0.2.0] - 2026-09-14

### Added

- News card in the bottom-left corner: photo, headline and as much of the summary
  as fits, rotating every 10 seconds. Top world and US stories come from keyless
  public RSS (BBC News, falling back to The New York Times), so the widget ships
  with no API key and no quota

## [0.1.0] - 2026-09-14

### Added

- Initial release: LumaGlass homebrew app for rooted LG webOS 10 TVs
- Liquid glass compositor theme with Rose Pine color palette
- Abstract wallpaper displayed through transparent Home screen
- Decluttered home layout with refactored UI strings
- `apply` command: Install mod via bind mounts, restart services
- `revert` command: Remove mod, restore original assets, restart compositor
- `persist` command: Enable/disable state persistence across reboots
- `fps` command: Toggle compositor FPS debug overlay
- `ntfy` command: Configure ntfy.sh integration for notifications
- `status` command: Display current mod state and configuration
- `log` command: View debug logs from recent operations
- Web UI app built with Homebrew Channel integration
- Self-updating via GitHub Releases
- Custom Homebrew Channel repository support
- Non-destructive install: all changes are mount-based, easily reverted
- Tested on LG webOS 10.2.1 (32-bit ARM userspace, Rockhopper chassis)

### Technical

- Build tooling: POSIX shell scripts, no webOS SDK required
- Deployment: ar-based IPK packaging, deterministic builds
- CI/CD: GitHub Actions + Gitea mirror workflows
- Compositor QML: Custom materials and shaders for glass effect
- Home app modifications: XML layout, image overlays, localization strings
- Persistent state: `/var/lib/lumaglass/` with auto-backup of original assets
