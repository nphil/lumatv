# LumaGlass — engineering handoff

Everything a person or model needs to pick this project up cold: how the mod
works, what was measured on the set, which approaches are dead and why, and
how to measure again. Facts here were observed on one set unless marked
[INFERENCE]. Credentials and the set's address are deliberately absent; they
live with the owner.

Start with [AGENTS.md](AGENTS.md) for the component map, build and install path
and the standing rules; this file is the dated record behind it.

Polish round 1 installed, 2026-12-02 (main `c2a7c885`): UI `6673ede2` → `5cf63840`, both helper copies `31e01342` → `479586b2`; compositor untouched. Accepted on the TV in a silent pass (receipt `/data/home/tmp/shots/polish1/`): dock and camera tiles focus by zoom alone with the name on the tile, Up from the clock lands on the profile pill and from weather on search, the editor's ring matches its card, the receiver's devices stay nested under HDMI 2 after 15 s, Bluetooth proxy has its icon, a picture write as a non-owner returns 403 `owner_only`, and the saver drifts at about 16 px/s with Up and Down holds changing the pace (about 80 and 16 px/s) through three holds in a row. The holds were sent by `ctl remote`, which sends no repeats. Untested: a real remote's hold, moving the All Apps tile, the Home picture switch after a video app (was 3.25 s), Prime Video ads past `Ready`, the saver's GPU cost against the old stepping. Open: a held Up or Down resets the panel dim (`paneldim.rs` `care_input_at`, needs a compositor apply); the profile pill's lit plate is fainter than the buttons'; "Dining Roo…" elides on a Smart home card.

Prime Video helper installed, 2026-11-27 (main `d58ceb55`): both helper copies `13fb649f` → `31e01342`. Prime reopened and requested `wave2`: source `6e939013`, filtered `8115ae9b`, protection `active`, no missed rules. The same source had previously been served unmodified because only six of seven pre-roll checks matched. Playback across an actual ad break remains unverified. HomeLabber receipt `299d3373-ebd7-44d8-a264-338bd69d8816`.

Profile dashboards installed, 2026-11-27 (main `a8c378be`): UI `397ff678`, helper `13fb649f`. On the TV the profile guide opened a blank draft on first entry; adding, sizing by cell, moving, removing, undoing and discarding a clock restored all five original widgets. At 120 Hz output, pointer hover and D-pad focus had no missed refreshes in 12 and 11 moving intervals (longest 8.4 and 8.3 ms). Input was injected; the physical gyro, new-profile creation and saving a named dashboard were not exercised on the set.

Home weather motion was off and was restored without enabling wallpaper motion. Changed sky pixels on the 5×9 Overcast card: 0% before, 9.54% after, 10.85% after returning from the guide; the static forecast region stayed at 0%. Receipts and original rollback binaries: `/data/home/tmp/dashboard-20261127-0cdcde52/`.

Live TV Tuner manual takeover confirmation was installed from `054ad163` (helper `5f9cee02`). On the TV, declining a retune or presenting a stale confirmation preserved the current stream; a fresh confirmation switched 34.1 to 2.2, and 2.2 and 2.3 streamed simultaneously on the same frequency. The prompt on a physical phone remains untested. Stock Plex DVR prompts and airing skips are unsupported.

Chip cursor and underline fix installed, 2026-11-25 (main cd7a8f76): lumatv-ui 4723e0e4 -> 1cb5ac54 live via `tv_install.py --only ui --now` (compositor f12ceef8 untouched; the diff from its base is UI-only). 120 Hz gate (panel 119.9): `settings-scroll` 3 runs and `home-widgets` 1 run 0 dropped; `apps-grid` 0 dropped in 3 of 4 runs (the first, right after the swap, dropped 3 with 1 burst over 20 ms). Accepted on the TV: Game Optimizer Input row, cursor on unselected HDMI 3, lifted chip without outline (`/data/home/tmp/shots/chip-cursor-on-tv.png`).

Two-microphone beam and the echo reference, 2026-11-25 (main 1f7e5191, 16:32 EST, `tv_install.py --only helper --now` under the lease, Marquee playing an AC-3 5.1 source, silent, one lease slot): helper `a43633e2` -> `149b9a83` (`bin/` and `payload/`, built by `helper/build.sh` with the bridge; the old file is kept as `lumatv-helper-a43633e2` in the install's backup dir for rollback). The install took 7 s (pid 4697 -> 16884): `aud_dsp_reset_count` 0, `voice.assistant` mic listening, the mic `hw:1,0` and the reference `hw:1,2` both RUNNING, and Marquee kept playing (`route=player`, dropped 0): its events log shows `truehd: helper not answering` and, by 16:32:27, `helper Ready, ready true`, with no `audible` line. Two changes. `Handle::tv_playing` had no caller, so the echo reference never opened and the canceller never ran on the set; the plugin now sets it while the screen is on or an app reports audio in `media.audio`. And a two-microphone beam (`helper/voice/src/beam.rs`; `voiceAssistant.beam`, default on, `false` in helper.json gives the plain sum) goes before the canceller. Measured on the set's own captures (`helper/voice/examples/beam_replay.rs`, an 80 s dialogue clip and 10 minutes of film audio): no false wake in any chain for both words; suppression against the plain sum 12.0 dB (plain sum), 11.9 dB (beam), 12.2 dB (a canceller per microphone, not used: 4.89% of a core against the 3% budget); the beam alone against the TV 0.01 dB, because the TV and the couch both lie on the pair's axis; 73 couch phrases woke 161 (plain sum) and 161 (beam) times; per 16 ms block on the set at a load average of 13.9, 343 µs mean and 823 at p99 (plain sum, 2.15% of a core) against 418 and 890 (beam, 2.61%); +0.26 MB resident. The reasoning and the rest of the numbers are in `docs/plugins/voice-assistant.md`. Not done: TrueHD or Atmos passthrough (an AC-3 5.1 source played: the reference's channel 0 held the bitstream and channel 1 PCM at -23.7 dBFS), a spoken turn with the canceller on the set, the canceller's lock and erle on the set (no topic reports them), the beam against sound from the side.

Home's return from the library, 2026-11-25 (main a5aa5209, Home in front, silent, one lease slot): compositor b4041d2b -> f12ceef8 and lumatv-ui 858e3950 -> 4723e0e4 (`tv_install.py --only compositor,ui --now`, video check run; 92d3cb70's build, 821dee23 and d3e659e7, ran the gates first). While a sheet (a stack-0 layer at z 100 or more: the library) covers Home, the floor target is not brought up to date, so it holds Home as the frame before the sheet and the renderer keeps that frame's account; in the frame the sheet leaves, the floor owes where Home differs from the account plus what it was behind by when the sheet came, and the three pages that owe the sheet's place copy the floor and draw the layers that changed. The floor is the render target Home already had (1920x1080x4 = 8,294,400 B): no target is added. 92d3cb70 held the picture only when the floor owed nothing as the sheet opened; Home is never still then, so 19 of its 45 returns on the set still drew 104/105/105 (or 94/95/95) layers and apps-grid dropped 0/1/0/1/3/0. a5aa5209 keeps that debt: 41 of 41 returns draw 40 (47 in four), 34 and 34 layers, the first at 5.4 ms of GPU done (max 5.8; 8.4-11.0 before), the second and third at 9.2 and 9.3 (max 11.5). 120 Hz gates, 3 cycles each: apps-grid dropped 0/0/0/0/0/0 (18 cycles, 751-754 flips a run; b4041d2b 1/0/2/1, 4626ca8d 2/2/0/1/1/2, 463b41b3 0/1/0/0), settings-scroll 0/0/0, home-widgets 0, weather-day 0. Host: apps-grid frames over 80 layers 9 -> 0, return frames 82 -> 38 layers at most, 0 frames differ from the frame drawn whole (the walk presses a dock key 50 ms before the library opens, as Home on the set is never still). ad6b324d's copy costs a first full-screen frame nothing: a page copies only what it owes from earlier frames, and a first frame's own changes cover the screen. b4041d2b against 463b41b3: the 0.3 ms is accounting and render-target creation, which the bursts do not use, and the same 95-layer frames take 4.8-9.1 ms between opens of one build, so medians of 8.8 and 9.1 ms sit inside the spread: no regression. The set runs compositor f12ceef8cf3d092c + lumatv-ui 4723e0e49da3e280 (`docs/research/apps-grid-open-burst.md`). Untested: a capture diff of the return on the set, a Home picture an app changes while the library is open, panels other than 1080p. The Weather credit line (d49895e4) is absent on the set, whose Weather source is Home Assistant (Pirate Weather), as designed; the built-in source was not switched on, so the caption has not been seen on the set.

Apps-grid bursts at 120 Hz, 2026-11-25 (main ad6b324d, Home in front, silent, one lease slot): compositor b4041d2b -> 4626ca8d (`tv_install.py --only compositor --now`, video check passed), gated, and replaced again by b4041d2b; the set runs compositor b4041d2b + lumatv-ui 33fc44d6 as before. The change: a page copies the page drawn last in any frame when the copy covers 75 % or more of the panel (`BURST_COPY_PERCENT`), so frames 2 and 3 of the library's open draw 7 layers (23,296 px) instead of the whole screen again (84 layers); the host compares every frame with the same frame drawn whole: 0 differ. Gates, 3 cycles at 120 Hz: apps-grid dropped 2/2/0/1/1/2 over six runs (b4041d2b 1/0/2/1, 463b41b3 0/1/0/0), settings-scroll 0/0/0, home-widgets 0, weather-day 0; GPU done over the burst flips median 8.5 ms, max 15.2 (18.1 for the first frame after idle). The open burst no longer flips late. The late flip left is the first frame of Home's return (85 layers, 2.07 Mpx, 11.0 ms against 8.33), and its frames 2 and 3 still draw whole because their own damage (40 %) leaves a copy of 60 %. Not better than b4041d2b on apps-grid, so b4041d2b stays installed and the rule stays on main. 0 needs that first frame under 8.3 ms (a Home page kept aside, or less glass); options with ms in docs/research/apps-grid-open-burst.md. The capture diff on the set was not taken.

Saver weather fixed, 2026-11-25 (source main 1f4cf591, Home in front, silent): lumatv-ui 33fc44d6 -> 858e3950 (`tv_install.py --only ui --now`, live swap). The saver showed the date alone because the helper's events carry the weather document without `state` (only the snapshot has it) and the saver required `state == "fresh"`; it now judges `fetchedAt`/`staleAt`. After LG's idle timer the saver showed the moon, 53°, Partly cloudy under the date, in the clock's block (both moved by (-5,-4) px between two captures, brightest pixel 91 of 255, cap 97), capture `/data/home/tmp/shots/saver-weather-after.png`; settings-scroll at 120 Hz: 0 dropped, VERDICT PASS. Compositor b4041d2b unchanged.

Apps-grid open with render targets cleared on the GPU, 2026-11-25 (main baac5b10, Home in front, silent, two lease slots): compositor f238da43 -> b4041d2b and lumatv-ui bd0cd310 -> 33fc44d6 (`tv_install.py --only compositor,ui --now`, video check passed; the replaced compositor is `lumatv-compositor-f238da43` in the install's backup dir). A new render target is cleared by one `glClear` on its framebuffer, where 33 band uploads did it; the frame ring's `D` line ends with ` tgts N PX px US us` for a frame that made targets. 120 Hz gates, 3 cycles each, panel 119.9: apps-grid (1 to 6 min after the apply) dropped 1, 0, 2, 1, all in open windows (4 of 12 windows lose one frame; 0 on b83b168b), settings-scroll (7 to 13 min) 0, 3, 0, home-widgets 0. No frame of any apps-grid window made a render target, so the open does not pay for target creation: its three full-screen frames (94-95 layers, 129-133 draws) are done on the GPU in 8.2 to 11.7 ms (median 9.1, 36 frames; 15 ms in the two windows with a late flip) against a refresh of 8.33 ms. Compositor at Home idle, 7 min old: Pss 74.0 MB (anon 41.3), UI Pss 52.5 MB (anon 36.3, no swap). NOT TESTED: the previous compositor 463b41b3 (main 4b931a87) with the same UI at equal age, so the cause of the open's drops is still unsettled; the source difference to it is the band clear, the warm-up chunk write and a trim refactor in `rustui/render`, nothing in the compositor crate. Bundles for that A/B are kept in /tmp/lt-compositor-ab on the build server: `prevc` (463b41b3 with UI 33fc44d6) and `fix` (what is installed), replacing `prev` and `cur` of the entry below.
Compositor A/B at 120 Hz, 2026-11-25 (main d7c55331, Home in front, silent): the previous compositor 463b41b3 (4b931a87 source, same UI 33fc44d6) was installed, gated and replaced again; installed now compositor b4041d2b + lumatv-ui 33fc44d6. 463b41b3 apps-grid dropped 0/1/0/0 over 3 cycles and settings-scroll 0/0/0; b4041d2b dropped 1/0/2/1 and 0/3/0. Open burst GPU done: 463b41b3 median 8.8 ms, max 11.4; b4041d2b median 9.1, max 15.2. Both drop an occasional frame on the apps-grid open, so the earlier 0 was luck and the surface sits on the budget; b4041d2b stays.


Heap fixes installed, 2026-11-24 (main 22bb2b81, Home in front, silent, two lease slots): lumatv-ui 29805874 -> bd0cd310 (live swap; carries the 'Ads may show' wording) and compositor b83b168b -> f238da43 with lib/x1heapshim.so 215dce28 -> 6ed135a3 (same source; the .so embeds the build path of the worktree). Compositor at Home idle, 10.7 h old before and 2.7 min old after: PSS 103.9 -> 66.5 MB, anon 70.9 -> 33.0, malloc arena 133.5 -> 100.7 MB. 120 Hz gates (panel 119.9) after the UI swap: all PASS, 0 dropped. After the compositor: settings-scroll 9/9 cycles 0 dropped (first batch's first frame 724 ms, cold after the restart), weather-day 0, home-widgets 1 dropped then 0 on rerun, apps-grid 1 dropped in 755 flips twice. KNOWN REGRESSION: `gate.py --surfaces apps-grid --cycles 3 --refresh 120` dropped 1, 2 and 1 frames in the open (0 on b83b168b) in three runs on the 34-minute-old compositor, and 1 and 1 in two earlier ones; cause not settled (a build of the previous source, 463b41b3 = main 4b931a87, is kept at /tmp/lt-compositor-ab/prev, the installed one at .../cur, for an A/B at equal age) (analysis in the memory map: the open is three full-screen frames of 8.4-11.6 ms GPU). Rollback: none kept for the compositor (rebuild from main 4b931a87); `tv_install.py` now backs up the files a staged or `--now` apply replaces to `--backup-dir` before staging, as the immediate installs already did.

Prime Video ad blocker repaired for Amazon's 23 November player, 2026-11-24 (main 390a10e7, 18:38 EST, `tv_install.py --only helper` under the lease, Home in front, nothing launched): helper `9e66db9d` -> `d9fab219` (`bin/` and `payload/`; built without lsbridge, so the set keeps its `luna-send` subscribers; restarted, pid 13667 -> 18178; the compositor untouched). Amazon replaced the LG player bundle on Mon 23 Nov 04:17 GMT (5,936,655 B, sha256 `1148d5a6...`, one file for every route). `enqueueMediaEvents` no longer opens with `this.applyDeferredEventTimestamp(e)`, so the one patch that matched on that call found 0 anchors, the all-or-nothing transform served the original player (`/v1/privacy`: `unmodified`, `media events: expected 2 anchors, got 0`) and the ads came back. The transform now matches that method by name and has 16 patches in two tiers: the ad patches are all required, the report patches are only listed as `missed`. New ones: the new-stack pause behaviour, the live pre-rolls (every `.showLivePreRolls.enabled` use must be a known form) and the ad beacon client. A player it cannot patch is still served unchanged, now with a helper log warning (`privacy: Prime's player ... was left as it is, so its ads may show`) and `Ads may show` in Settings instead of a count that includes it. On the set after the swap: the front serves 5,937,183 B with sha256 `f67239a2...` (the offline patched hash, 14 `__HOMEBREW_NOADS`; the original has 0), 1.10 s for the first fetch after the start and 0.83 s warm, `Cache-Control: no-store`; the per-TV CA is unchanged (`FA:17:5D:5C...46:BF`, serial `55A21051...`, the same in `prime-ca.pem` and the app's `certs/359816ee.0`) and TLS verifies against it; `/v1/privacy` `amazoff` is `active` with route `wave2` `patched` and no `missed`; 13 `luna-send` subscribers as before and no `lumatv-lsbridge`; `/status.json` lists `heavy` and `mobile`; no error lines in the helper log. The Settings wording change is on main but not installed (helper only). Not measured: Prime's own fetch and whether the ads are gone; that is the owner's restart of Prime, which reads the player at launch. `tv_install.py` wants a deploy tree whose `cutover.sh` and `compositor.sh` are the repo's; with no build, `--deploy` pointing at a directory holding only those two copies was enough for `--only helper`.

CMA guard-off experiment, 2026-11-24 (main ccae45dc + a throwaway build, 14:08-14:22 EST, `tv_install.py --only helper` under the lease, Home in front, nothing visible launched): helper `9e66db9d` -> `59688e98` (the same source plus a flag file that skipped the broker and the 40 MB check; not on main) -> `9e66db9d` again (restarted, pid 31201 -> 4687 -> 13667; the compositor untouched). Two 1080i starts at `CmaFree` 3-7 MB with nothing closed: one clean, one with a 1.6 s first picture that the engine ended, so the broker stays (`docs/research/cma-holders.md`). `theme.json` was byte-identical afterwards (sha256 `87850761...`). Launching Apple TV by hand as the fifth app at `CmaFree` 3 MB with prewarm off made the set close every background app, LumaGame included.

Tuner helper `9e66db9d` installed, first-picture timing and converter CMA, 2026-11-24 (main c86b09da, 13:29-13:39 EST, `tv_install.py --only helper` under the lease, Home in front, nothing visible launched): helper `5c4f059d` -> `9e66db9d` (`bin/` and `payload/`; restarted, pid 30721 -> 31201; the compositor untouched). On the set `/status.json` `transcode.profiles[]` carries `interlacedFps` 30 on both listed profiles (`heavy`, `mobile`) and `/lineup.json` carries `interlaced` with `height` and `fps` on the 51 channels the tuner has seen (2.1: 720, 59.94, false; 2.2: 480, 29.97, true). First picture of 2.1 (720p60) from the request, 5 tunes each, alternating (`venc/tools/firstpic.py`, the programme's first I picture past the plain stream's slate; H.264: the first IDR): cold tune plain median 1.56 s (worst 1.65), `heavy` 1.59 s (1.63); same-RF retune plain 1.07 s (1.48), `heavy` 0.98 s (1.56). `heavy` adds nothing measurable: the medians differ by +0.03 s and -0.08 s inside the spread of the wait for the station's next key frame (the helper's log: tune 0.0-0.5 s, picture 0.1-0.9 s), and the converter opens in 13-32 ms. A first run that took the plain stream's slate I picture for the first picture read 0.05 s plain against 0.65-1.46 s heavy: a client sees the slate at once on a plain stream and nothing on a heavy one until the programme. One `heavy` stream of 11.11 (`CmaFree` 87 MB, nothing closed) raised `nr_alloc_cma` by 9,580 pages (37 MiB) and lowered `nr_free_cma` by 9,777 while it ran; both were back within 9 s. `docs/research/cma-holders.md` has the zone map and corrects the driver-held figure to 270 MiB (the entry below counts it as 276 in the guard's unit of 1000 kB). Untested: the gate beside a GFN stream (Main arranges it with the LumaGame chat), the unguarded start, the Marquee window-buffer release.

Settings page staging installed, 2026-11-24 (main a004637d): lumatv-ui 7c81317a -> 29805874 live via `tv_install.py --only ui --now`. 120 Hz gate (panel 119.9): `settings-scroll` 3 batches of 3 cycles, 0 dropped in all 9; `home-widgets` 0 dropped; `weather-day` 1 dropped (max GPU 10.0 ms, 30 late frames unexplained), not investigated.

Settings page staging, 2026-11-24 (main 51f8e304 + this change; nothing installed on the TV, the 120 Hz gate not yet run on it): the judged drops of `settings-scroll` (6 of 9 runs on UI `7c81317a`) are not the open's first draws but the page switches of the rail walk, where a page is made, uploaded and drawn in one frame: +5.97-6.0 s (the first step of the walk up: 285-296 ops, 69 layers, 1.5 Mpx) and +6.86-6.91 s (the page after the walk rests: 244-245 ops, 72 layers), 9.1-9.9 ms of GPU against 8.3 ms (rings of `/tmp/perf/gate-1124-1000..1050`, read with `docs/research/perf/ringsum.py`). Now, at 120 Hz with at least 160 layers and 64 groups free in the scene, a page or tab chosen after the open is made in an inert group beside the page on screen (24 layers a draw) and shown by one `set_inert(false)` 54 ms (six refreshes) after its last layer; the page on screen keeps its look, but its focus and lifts are released when the stage starts, and a rail step within 200 ms of the last gives the stage up. Host (`tests/host_budget.py --refresh 120 --surfaces settings-scroll`): the first heavy frame of the walk up moves from 11883 to 11974 ms and its UI time falls from 3.6 to 0.8 ms; the host's gate passes. Untested on the set: the 9-run gate, the dock and weather-day gates, whether 54 ms lets the compositor take the textures [INFERENCE: its tidy budget is 2 ms a frame], and a Home that leaves under 64 groups (the page is then made as before).

Tuner broker verified on the set, interlaced fields, gate ledger and CMA holders, 2026-11-24 (origin/main + this change; helper `33b3673d` -> `5c4f059d` (= `51f8e304`) on the set, venc `9f922bdb`): with Marquee, Netflix, Prime Video, Apple TV and Live TV all resident (`CmaFree` 3 MB) `?transcode=heavy` on 11.11 closed Live TV and Apple TV in the owner's order (`prewarm: closing com.webos.app.livetv for 40 MB of CMA (2 MB free)`, then `com.apple.appletv` at 33 MB free), the converter started 44 ms later (`xcode: job 1 running after 44 ms (0 restarts)`), the stream was H.264 1920x1080 30 fps, 20.7 MB in 18 s, and the closed apps were not relaunched afterwards (the policy's 70 MB floor held at 77 MB free); `system.prewarm` was put back as found. New in this change, host tests and clippy only until it is installed: `/status.json` `transcode.profiles[].interlacedFps` (30 on all six, `null` where the output is 50 and up) and `/lineup.json` `interlaced` with `height` and `fps` per channel (left out until the channel's MPEG-2 picture has been seen on air), with the client rule in `docs/plugins/live-tv-tuner.md`; and the gate (`xcode/gate.rs`) counting the media server's units (`VDEC` 4, `G1_MSVC` 4, `VENC` 1, read from `umediaserver_resource_config.txt`) so a game in front (LumaGame, Punktfunk) lets the converter run while its own pipeline is up and the units are free, where any app in front closed it before. Untested on the set: a GFN stream beside the converter (the game's `currentAppId` in `getActivePipelines`, `CmaFree` during the stream, whether the chain starts) and the new helper. `docs/research/cma-holders.md` attributes the 510 MB held with every app closed (276 driver allocations that no app releases, about 210 system-service heaps), shows that only Marquee holds device memory while hidden (about 52 MB) and that LG's hibernation is off for these apps, and specifies Marquee's window-buffer release; not measured there: a hibernated app's reopen and playback, the driver behind the 276 MB, and a start with `CmaFree` near 3 MB.

Snapshot resume and the 120 Hz keeper installed, 2026-11-24 (main 1fdf1ff6, 11:25 EST, panel on at Home, `tv_install.py --only compositor --now` under the lease): compositor `33628740` -> `321b8a9d` and `lib/x1heapshim.so` `af201702` -> `6c57ea61`; sm `e6de36b8`, UI `7c81317a` and feeder `d9194794` untouched; the install's video check and a second one at the end passed (`picture`, connected after 1 s). The build carries the snapshot resume of `afa699f2` (app pictures 960×540, at most eight, 16.6 MB; a reopened app shows its picture on the first frame of the open motion and dissolves into the live window over 140 ms after its first fresh frame; a video-only app gets a card from the active theme, `#191724` until the shell sends a palette) and the keeper of `68194821` (a video that leaves the panel outside 115–125 Hz is followed by a 30 fps black clip through the ES pipe under the UI; on by default, `ctl retime off` or `--no-retime` turns it off; its guard is `!enabled || refresh_policy.manual`, no longer the UI's refresh setting). Measured on the set: `osd_irq` 120/s at idle Home, 121/s in Netflix and Apple TV with the UI at 60 Hz, 124/s in Marquee at 120 Hz, and the keeper's own reading 119.9 Hz, so the guard holds in the default 60 Hz mode. Marquee, Netflix and Apple TV each reopened from Home; each leave stored one 960×540 picture (2,073,600 bytes), the Marquee and Netflix reopens used theirs (the store count fell by one) and Apple TV's was still held 0.3 s after the call. Captures 30 to 180 ms after the launch call show Home, never black. Not established: that the first frame of the open motion is the picture or the card (a `ctl capture` takes about 1.5 s while an app opens, so the motion was never sampled); Netflix showed black for about 0.4 s (+1.9 s and +2.1 s after the call) before fading in, either its own first frame or a missing picture; the largest transition frame gap read 94 ms with the captures running. Untested: the LumaGame morph's round corners and the keeper's return. A 25 fps `--pipe smp` clip under Home reached `vFreq 300` but left the panel at 120 Hz, so the keeper never ran; no 72 fps or *Backrooms* run was made, so the blank (vsync gap, `localmute`, `lvds.black_out`) and the time back to 120 Hz are unmeasured; `game/vrr-probe/blank_probe.c` and `analyse_blank.py` sample them every millisecond. Left: Home in front, transitions `auto`, the Denon back to on, 0.34, unmuted, TV Audio.

Trace-ring picture lines installed, 2026-11-24 (main 4b931a87, 12:09 EST, panel on at Home, `tv_install.py --only compositor --now` under the lease): compositor `321b8a9d` -> `7d505f69` -> `b83b168b`, `lib/x1heapshim.so` `6c57ea61` -> `215dce28`; sm `e6de36b8`, UI `7c81317a` and feeder `d9194794` untouched; the install's video check passed. `ctl ring` carries an `L` line per drawn frame (front app, layer `snap`/`card`/`fade`/`live`/`none`, live items, video holes, `have`, open-motion opacity) and `S` lines for a leaving app's picture (saved, declined with the reason, dropped). Reopen from Home (transitions on): Netflix and Apple TV show their picture from the first frame (+0.12 s and +0.05 s after the launch call) and dissolve to the live window by +0.65 s and +0.43 s; Netflix's own live frames are black from +0.7 s to +2.3 s (video hole from +2.3 s), so the black captures are its first frames, not a missing picture. Marquee keeps its window and buffer while away and shows live content from the first frame (+0.03 s); it has no saved picture. Keeper, Backrooms (Dolby Vision 24p) then Home, three runs: panel 96 Hz in playback, source clears 0.08 to 0.11 s after the key, clip starts 0.41 to 0.47 s, panel in 115 to 125 Hz at 0.95 to 0.96 s, clip stopped 1.59 to 1.64 s; longest vsync gap 10.6 ms (a 96 Hz frame), no `black_out`; `localmute` 777 sets at the source clear and is the same with the keeper off. A 72 fps clip (144 Hz) returns the same way (0.95 s, longest gap 8.6 ms). Untested: the LumaGame banner/cover morph corners (no slow-motion knob) and any visible blink of the panel itself, which no counter shows.

Multi Link Plex route and the Settings open gate, 2026-11-24 (main 8b7ba4bc): the helper follows the Plex server's address (an established connection to port 32400, else the last one seen in `multi-link/plex-host`, else the plex.tv account's) and, while Multi Link is on and Wi-Fi is a candidate, pins that private address to wlan0 through the wired gateway (`192.168.5.10 via 192.168.1.1 dev wlan0 src 192.168.1.180`), journalled and put back when the address or Wi-Fi changes; the ARP guard and rp_filter 2 are unchanged. Installed helper `992547f1` -> `50b0dcc4`. On the set: the route is present after the helper start, `/identity` from the TV answered three times over wlan0, Marquee played Backrooms 15 s with wlan0 and eth0 both carrying (167 + 60-75 Mbit/s, play 1000 pm, 0 failovers) and Community; the Denon was lowered for each and restored to 0.34. Untested on the set: a server address change while running, Wi-Fi loss with the pin set, the page text. The `settings-scroll` gate at 120 Hz, 3 cycles, UI `7c81317a`: dropped 2, 0, 1 and 1, 0, 2 and 1, 0, 2 over about 2285 flips (6 of 9 runs fail on 'dropped'; 0 over 20 ms bursts); every drop is 13-40 ms after the first key, in the first draws of the open, with the UI process about 13 ms and the compositor 8-11 ms busy in that gap. Not a page switch. Making 8 layers a draw instead of 24 did not help (1, 2, 3 dropped; UI `86857445`, reverted in bd1691b9, `7c81317a` put back). Open: find what the first draw does besides layers.

Tuner H.264 and CMA on the set, 2026-11-24 (origin/main + this change; helper `50b0dcc4` -> `4ebc8ea1` -> `6496678b` -> `33b3673d` on the set, venc `9f922bdb`): `heavy` measured silent for 60 s from the host, CPU the load on the whole TV: 11.11 1080i 1920x1080 29.99 fps 9973 kbit/s, 3.0 s to the first picture, 16/15/18/12 % per core; 2.1 720p60 1280x720 59.96 fps 7862 kbit/s, 1.7 s, about 17 %; 2.2 480i 720x480 29.99 fps 2674 kbit/s, 1.7 s; 5.3 (720p60) 59.87 fps 6684 kbit/s. `mobile` on 11.11: 1280x720 30 fps 3474 kbit/s. SD aspect: the encoder's SPS already had a VUI and `annexb_set_sar` skipped it, so no ratio reached the stream; fixed, and on the set 2.2 reads 32:27 (16:9 at 720x480) and 69.4 (704x480, 4:3) 40:33. No software H.264 encoder exists in the code (the only encoder is `/dev/venc`). `/status.json` lists heavy and mobile. CMA: with four kept apps resident `CmaFree` is 3 of 692 MB, below the 40 MB the wedge guard wants, and the 1080i request fell back to MPEG-2; with all five closed it is 181 MB. Closing frees: Netflix 32, Prime Video 35, Live TV 32, Marquee 11, Apple TV 15 or more (floor 3 MB). Tried on a resident hidden app, no CMA freed: SAM `pause`, memory-cgroup `force_empty` (14 MB swapped), `drop_caches`, compaction, `setRequiredMemory {appId, requiredMemory}` (accepted, closed nothing); `MADV_PAGEOUT` is not in the 5.4 kernel; LG already swaps hidden apps (Prime 107 MB, Apple TV 76, Netflix 39, Marquee 20). Not tried: LG's own app hibernation trigger and releasing a hidden window's buffers in the compositor. Not working yet: the broker (`prewarm/room.rs`) found no app to close on the set (`3 MB of CMA is free and the converter needs 40`, nothing closed), so it is unverified; the refusal now logs what it saw (kept, running, playing, front). The backoff for apps that vanish is tested on the fake only. The kept apps were relaunched within seconds of being closed by hand, with the old policy. Untested: a game stream beside the converter (the converter's decoder is the V4L2 `video21` node, outside UMS's 4 `VDEC`; the encoder is not used by LumaGame), a 30-minute run.

Tuner H.264 at the station's size, 2026-11-24 (main 69b6dc79 + this change; nothing installed on the TV and nothing measured on it): `?transcode=heavy` is progressive at the station's own size and rate (1080i to 1920x1080 at 29.97, 720p60 to 1280x720 at 59.94, 480i at its own size) at 9 / 7.5 / 5 / 2.5 Mbit/s by picture, and the child writes the pixel aspect ratio into the SPS for SD and anamorphic pictures (40:33 for 704x480 in 16:9) in place of the old refusal. `GET /status.json` gains `transcode` (`{enabled, profiles: [{name, codec, maxHeight, progressive, kbps}]}`) and lists `mobile` only, the one profile measured on the set. The premise that `heavy` kept interlacing was wrong: the child always made progressive frames, and the decoder's display DMA gives one picture per frame [INFERENCE from `v4l2_gps.c`]; 59.94 from 1080i is out (the H1 needs 24.7 ms a frame at 1080 against 16.7). Host: `venc/test.sh` (the SAR read back with ffprobe), `lumatuner` 135 tests, `lumaxcode` 61 and `lumatv-helper`'s `xcode::` tests pass, and clippy `-D warnings --all-targets` is clean for the three crates. Four other `lumatv-helper` tests fail in code this change does not touch (the plugin runner as root, the HA plugin's screens fixture, the weather card's attribution, and the hue colours test under load; it passes alone). Not done: `heavy` at 1080 and at 59.94, the `internet` profiles, first-picture time, CPU per core and the frame check are unmeasured; each joins `MADE` in `helper/app/src/xcode/codec.rs` once measured under the TV lock.

Game Optimizer page, 2026-11-24 (main e398cfb3): lumatv-ui 5d1b82f9 -> 7c81317a installed live under the TV lock, no power key (helper and compositor untouched; the set was on, Home in front). Settings › Inputs & devices › Devices › Game Optimizer opens the native page (`ctl shell show settings gameopt` or the row). On the set, writes through the settings service with the page's payloads, each read back and restored (26 of 26, state identical afterwards): per-input keys at `{gameInput: hdmi2}`, `gameMode` as the whole object (HDMI 3 on and back; `uhdDeepColor` stayed 4k), a dashboard tile swap, OLED Motion on the three game picture modes and TruMotion for `com.webos.app.hdmi2`, Dynamic Tone Mapping off and HGiG, AI Game Sound, Game Equalizer and one band as a whole array, a stabilizer as a number at an explicit genre dimension and Reset with that dimension. Through the page itself: Down, OK on Game Optimizer turned HDMI 1 on and OK again off, read back from LG's settings each time; capture matches the render. Untested: the genre rows and Reset on the live signal (no game input was in front), 144 Hz Mode (this set's `supportHighFrameRateMode` is off; LG's keep-or-revert prompt is not built), QFT (LG hides it on this set), the Dolby Atmos tile (offered here, since the set's sound mode type is Dolby Atmos, but not chosen).

Weather hours and plugin pages, 2026-11-24 (main 496d23cd, gate surface 8235ecf8): helper 9ec753c5 -> 907e9174 and lumatv-ui fdefd797 -> 5d1b82f9 installed live, no power key (helper since replaced by ArpFix d9d93614, built on top of it). With Home Assistant as the source the helper fills the hours after the entity's 36 from Open-Meteo: the cache went from 36 to 168 hours (to 12-01 08:00). On the set: Today (8 AM to 11 PM), Fri and Mon, the last day, each show their by-time view; Home's Down/Right/OK enters the card on Today (the bar's first button has focus when Home opens, so right, right, OK is Cameras by design). Multi Link page watched 63 s, 36 captures, rows steady (14445 to 14491 bright pixels, no blank; the blank was not reproduced on the old build either, so the fix is from the code path and its test). 120 Hz gate, 3 cycles, panel 119.9 Hz: weather-day (new surface) passes all checks, 0 dropped; settings-scroll 1 dropped, 0 over 20 ms after a motion (Settings code is untouched by this change). Untested: a plugin page during a real helper restart, Open-Meteo unreachable on the set.

Helper `f98d7788` -> `3ede3107` (main 8e40c05e, tuner stream diagnostics) at 16:40 EST, then helper `83bc5e2d3613e124eda1cbe9675be2ee17c19e164be97ab7830c69667a7eeac1` and lumatv-ui `24ae712632d7cc84b90809ab71d618926e5ebf37d5ee5af879e83aa6f097f2e6` (replacing `7635037b`; main 074750a6: tuner glyphs, glass-pill task manager numbers) at 16:48 EST, under the TV lock. UI by live swap, compositor untouched (`3ba09192`); audio-passthrough and voice-assistant still enabled.

## Task manager header pills, 2026-11-23 (main f2a090f3)

The numbers are theme-glass pills with flat pictures (core bars, segmented memory, GPU ring and disc, thermometer). Installed as part of lumatv-ui `24ae712632d7cc84b90809ab71d618926e5ebf37d5ee5af879e83aa6f097f2e6` (live swap, compositor untouched). On the set at 100 % text, dark theme, with the browser open: all four pills drawn, 56 °C muted (`/data/home/tmp/taskmgr-header-shot/tv-pills.png`). Host scenes dark and light at 100 % and 200 % text passed the tests and lint. Not checked on the set: light theme, 200 % text, the warning and danger temperature colours (the set stays calm at 56 °C), the frame gate.

## Task manager System sheet, rescue and gate regression checked on the set, 2026-11-23 (main a63e7924)

Run under the TV lock on the installed set (compositor `3ba09192`, UI `7635037b`, lumatv-sm `e6de36b8`, tools/lumatv `6f982df3`, helper `f98d7788`; nothing installed or changed). Screenshots and gate JSON: `/data/home/tmp/taskmgr-checks/`.

- System sheet, Restart the TV: confirm opened with Cancel focused, Cancel returned to the sheet, uptime unchanged (50813 s). Never confirmed.
- System sheet, Restart LumaTV: Cancel and Back both cancel. Confirmed with LumaBrowser open: the browser got its close 0.2 s after the quit, compositor/UI/sm pids changed within 3 s (9001/9351/8877 -> 13719/13896/13629 on the second run), Home in front, failure count 0, no crash bundle.
- System sheet, LG Home: LG's launcher in front (`getForegroundAppInfo` `com.webos.app.home`), sm exec'd LG's compositor in place, bundle kind `escape` ("the task manager"), no failure counted. Launching `org.nphil.lumatv` brought LumaTV back; same compositor, UI, sm and helper hashes, plugins connected again.
- Rescue, Back 3 s: a virtual remote (uinput, key bits 773 and 412 only, which lumatv-sm reads and the compositor does not route) held Back with the compositor answering pings. At 3.0 s sm logged the rescue, kept one bundle (`rescue: Back held 3 s, task manager did not open`, kind `problem`) and restarted LumaTV; failure count 0.
- Rescue, Back 10 s: with `tools/lumatv` made non-executable for 4.5 s the 3 s restart was refused ("cannot be run"), and at 10.0 s LG's Home came forward with an `escape` bundle.
- SIGSTOPped compositor with Back held 3.6 s: the heartbeat wins, not the Back rescue. LG's Home was in front 2 to 3 s after the stop, bundle `heartbeat: two beats missed`, failure count 1 until the relaunch of the app (0 after). The two paths race, so the Back rescue is only reachable while the compositor still answers pings (a hung shell or task manager), which is what the test above exercised.
- `kb.py` keys cannot test the rescue: they come from the SSAP device, which lumatv-sm rejects.
- All bundles made here were deleted and `latest`/`pending` put back. The 8-bundle limit had already aged out two old ones while testing (the oldest, `20261101-142407-001`, and one before it).
- `tools/lumatv video-check`: `picture`, "connected after 1s", exit 0 with the task manager closed, open and closed again.

Regression, `quick-settings` first frame at 120 Hz: five runs of `gate.py --surfaces quick-settings --refresh 120 --cycles 3` (6 windows each). Opening: 0.5 to 13 ms in all 15 windows. Closing (Back), ms: run 1 69, 18, 60; run 2 71, 65, 64; run 3 73, 65, 72; run 4 34, 68, 71; run 5 58, 68, 68; 13 of 15 above 50 ms. The compositor now holds a Back until its release to tell a tap from the task manager hold (`10d6f2e2`, `keys.rs`), so a Back close starts after the tap: the gate's injected tap is 50 ms and the first frame is the tap plus 10 to 20 ms of drawing. With a 100 ms hold (`kb.py` BACK:20 and BACK:100 both hold 100 ms, its loop steps in 100 ms) the close first frame was 111 to 124 ms. Load does not explain it: the same runs open in under 13 ms and the load average was 14 with the CPU mostly idle. The two closes under 50 ms (18, 34) are other frames in the window, not the response. The earlier 17.9 ms run predates the Back hold. No UI change is involved, so the `1b3d31e4` build was not tried. Left as it is: whether Back acts on its press over LumaTV's own panels (the Input key does) or the gate judges Back closes from the release is a product choice.

Untested: Restart the TV confirmed (never done), its refusal while the pixel refresher runs, the task manager over a real playing video app (video-check plays its own clip), 200 % text and light mode on the set (no helper route sets them; the Settings page writes `material` and `type.scale` into theme.json).

## Task manager installed and checked on the set, 2026-11-23 (main d172f28a, helper from 76430ee3)

Installed under the TV lock, old -> new: lumatv-compositor `3cafb86f` -> `3ba09192`, lumatv-ui `542c9806` -> `7635037b` (header strip included), lumatv-sm `26eca8b5` -> `e6de36b8`, tools/lumatv `666d8153` -> `6f982df3`, `lib/x1heapshim.so` `2abb40a6` -> `3ecc4c5b`, helper `09cab7f6` -> `f98d7788` (built from main 76430ee3: audio passthrough device-number match, tuner cache, camera cool-down). The feeder was left as it was (`d9194794`; only a local build hash differed). Compositor, UI and sm applied live with `tv_install.py --now`, the video check passed each time; audio-passthrough and voice-assistant are still in the enabled list after the helper restart (their on/off state was not exercised).

Defects found on the set and fixed on main: the own-app filter matched every `org.nphil.luma*` id, so LumaGame and LumaBrowser had no card and no hook (`a895529e`); the app manager lists a launcher script's pid while the Wayland client is its child, so a stopped app was not seen as hung and Quit left the window behind (`bbc02c55`); quitting the app the task manager was opened over closed it when the next app came forward (`d172f28a`).

Checked on the set: Back held 500 ms does not open it, 700 ms does (codes 158 and 412), a single Back on Home does nothing, a held Back over the open quick panel parks it; the numbers sampler stays at 0 samples while closed and costs about 220 us per sample at 1 sample/s open; a SIGSTOPped LumaBrowser shows "Not responding", Quit ends it (2 of 2 processes) and the card goes, LumaGame's card shows its own picture through the hook, and Quit through the hook ended the LumaGame session cleanly (the UI exited "LumaGame closed", status 0). Frame gate at 120 Hz: `switcher` (task manager open, walked and closed) passed, p90 render 1.90 ms, 0 dropped over 986 flips, 0 over 20 ms, RSS flat; default surfaces with it closed passed except `quick-settings` (first frame 68 and 71 ms against 50, no burst found; the compositor's drop count was 1 then 0); not shown to come from this work. Receipts: gate output and JSON in the agent's scratch, not kept.

Untested: the System sheet actions on the set (Restart LumaTV, LG Home, Restart TV refused during the refresher), the rescue freeze test (SIGSTOP the compositor, Back 3 s and 10 s), `tools/lumatv video-check` with the task manager over playing video, 200 % text, light mode on the set. Worker-only test failures: `frame_syscalls` (seccomp SIGSYS) and `page_alpha` fail on the build worker, not confirmed as environment-only.

Light-mode contrast, owner decision: fix palette-wide, later. Cancel is white on (161,137,189) = 3.08:1 and the danger label (180,99,122) on (243,226,223) = 3.35:1 against a 4.5:1 target; the accent ink in `rustui/lumashow-ui/src/lucent/resolve.rs` (`contrast_ratio` is there) is used by `rustui/ui/src/kit/button.rs`.

## Task manager header strip, 2026-11-23 (main e5ff3d58)

Installed ui c1f65816592022c8b81fde581fb3152871a8337276f5f7eaad5b4666e4fec2b0 (replaces 501c86c3) by `cutover.sh ui-swap`; compositor untouched. The stats are one muted header line across the top (CPU with a bar per core, Memory, GPU, Temp) and the cards are centred below it. Checked on the set: task manager opened over Marquee and LumaGame, the strip and the cards drawn as in the host scene, closed again (`open` false). Untested: 200 % text on the set, the frame gate.

## Channel change timing, the second soak and the damaged slice, 2026-11-23 (main f35c05f2 on the set, setting off again)

A converted stream reaches its first whole key frame as soon as a raw one does. Over 12 channel changes each (5.1, 11.11, 30.1 and 2.1; the page's slates off for the raw ones), the first whole key frame reached a client at a median 1.75 s raw (0.83-3.41) and 1.72 s with `?transcode=mobile` (1.23-3.22). The helper logs the phases of every change (`streams 11.11 after 2.2 s (tune 0.5, tables 0.6, picture 1.0)`): the tune takes 0.4-0.9 s, the tables 0.1-0.7 s and the wait for the station's next key frame 0.1-2.0 s (30.1 sends them furthest apart). Opening the converter takes 17-33 ms. The first H.264 key frame follows the stream's first bytes by a median 0.25 s (0.11-0.49); a raw stream's whole key frame follows its first bytes by 0.19 s. With slates on, a raw stream starts with its slate at 0.08 s and the channel's picture comes at the figures above. Cuts that remain, by size: starting from a cache of the channel's last PAT and PMT instead of reading the tables (up to 0.7 s, and the seconds a weak multiplex takes); routing a channel's last PIDs from the lock after a helper restart (the first visit's picture wait was 1.0-2.0 s against 0.1-0.7 s later); the player's own probe and start threshold. `venc/tools/chbench.py` times a change as a player sees it.

The damaged slice of the first soak is not a fault: `error while decoding MB .. bytestream -5` was the last picture of each 15 s sample, which the player cuts mid-picture; with frame threads the decoder runs ahead of `-frames:v` and reports it. On one thread no sample has an error before its last picture, and the samples of the second soak show the same message at the last picture only (bytestream -7 to -11).

Second soak, 17.7 min at Home (28 min with the first; stopped there for the timing runs): 7 H.264 connections (1060 s), 28.8-30.0 frames/s (30.1 carries film with pulldown), 4387 kbit/s, no continuity errors, time-stamp steps back or lost sync, longest gap 0.58 s, child CPU mean 11.9% (max 24.6%), helper memory 31.9 -> 31.5 MB (max 32.5), `CmaFree` at least 89.6 MB, load at most 16.4. The helper was killed at minute 8: the stream ended, the next connection was refused and the one after was answered H.264, its first picture 3.6 s after the restart. Settings opened over Home for 20 s did not stop the conversion: the TV keeps reporting `com.webos.app.home` in front while it is open (so `soak.py --app` now defaults to LumaGame). LumaGame launched during a conversion stepped it aside: the page said `Paused: org.nphil.lumagame is in front`, the job ended with `the video hardware is on hold (app: org.nphil.lumagame is starting)` about 0.25 s after the launch [INFERENCE: from log times], and `CmaFree` returned to 150 MB when the app was closed.

The tap's `blended` point gives its buffers (960x540, one) like `display`; `osd` fails at REQBUFS with ENOENT (`vt_set_plane_property loc[4] ... timeout_rem[-1]`, stride 0: no OSD surface). `lumatv video-check` runs on the set, not from the dev machine (there it reads `unknown power state` and skips): `ssh tv 'cd /media/developer/apps/usr/palm/applications/org.nphil.lumatv/tools && sh ./lumatv video-check'`. It read `none` (`ERROR_INTERNAL`) once, a minute after LumaGame and Settings had been opened and closed, and `picture` (connected after 1 s) on the next run.

Not tested: the profiles other than `mobile`, 1080 decoding beside Live TV or Marquee, the AC-3 sound in a player, Marquee's phone apps, standby, the tap's frames (`STREAMON`/`DQBUF`) and 30 minutes in one run.

## On-TV transcoder installed with its setting off, 2026-11-23 (main f35c05f2)

Helper `2db91857` -> `ebfb9f1d` -> `09cab7f6` (both copies; only the helper restarted, standby, compositor and UI untouched), built from main `f35c05f2`; the first swap also brought in main's `43b37e6c` (a plugin rename). It embeds the arm64 child `lumatv-venc` `d156fafc` (154,744 B). The Live TV Tuner's setting *Make H.264 for players that ask* was on for the tests and is off again: the page says `Off`, `/tmp/lumatv-xcode/` is gone and no child runs. Commits: `3124fd41` (NEON scaler), `5fec36d2` (capture tap call order), `11807598` (`lumaxcode`, the engine), `88e9e0fa` (the tuner's `?transcode=` and the setting), `f35c05f2` (the page hears a hold), `166a54cc` (`venc/tools/soak.py`). The TV was left as found: `failed_units` 7, no holder of the video nodes, `CmaFree` 146 MB; `video-check` was not run (the owner was using LumaGame).

Measured: the scaler 15.9 -> 5.5 ms a frame, 1080 into 720p 31.7 -> 17 ms flat out, 10.4 min of the soak at Home (five H.264 connections, no continuity errors or time-stamp steps, a helper kill recovered in 2 s with the first picture at 4.2 s, helper memory steady at 31 MB), LumaGame coming forward (not started by the soak) and every request after it being MPEG-2 (that it ended the running stream is inferred), and the tap's buffers at 960x540, 1280x720 and 1920x1080. The numbers, the damaged slice ffmpeg reports about once a sample on scaled stations (cause not found) and the tap's cause are in `docs/research/hw-transcode.md` (Wired into the tuner).

Not tested: 30 minutes at Home, the time an app takes to get the hardware (the log had rotated the line out), the profiles other than `mobile`, 1080 decoding beside Live TV or Marquee, the AC-3 sound in a player, Marquee's phone apps, standby, `soak.py --app-at`, tap frames and the tap's `blended` and `osd` points. To do: a 30 minute soak at Home (the owner away from the screen) with the helper's xcode log lines kept by the soak (the TV's log rotates in about 5 min), a 60 s capture per profile decoded with ffmpeg to find where the damaged slices come from (the child's units or the stream's packets), and Marquee's phone apps requesting `?transcode=mobile`.

## On-TV transcode: decoder and `xcode` child measured on the set, engine not built, 2026-11-23

Nothing was installed; the TV stayed at Home under the lock and was left as found (`video-check` picture, `failed_units` 7, resets unchanged, no holder). `venc/` gained the decoder session (`vdec.c`, `vdec_abi.h`), the child `lumatv-venc xcode` (`xcode.c`, protocol `xcode_proto.h`), a CPU scaler (`scale.c`), `tools/es2au.py` and the fake decoder in `tests/fake_sys.c`; `venc/test.sh` runs the unit tests, the child over pipes and the process mode. The results are in `docs/research/hw-transcode.md` ("Measured on the set"): 720p60 MPEG-2 to 720p29.97 H.264 at 9 ms a frame and 44.6 dB, 1080i to 1080p at 24.7 ms, 1080i to 720p at 31.5 frames/s flat out, and the interlaced MPEG-2 arrives as top fields.

To do, in order: (1) the engine as a standalone Rust crate (`helper/xcode`: one job at a time on the encoder, live over recording over replay, preemption within 1 s when an app needs the decoder, supervision of the child with kill escalation, events started/paused/resumed/error, `save_last` over a bounded ring) that speaks `xcode_proto.h`. (2) The tuner's `Codec`/`Convert` over it and a plugin setting, off by default, in `helper/app/src/tuner.rs`; send the PES PTS as `pts`. (3) Vectorise `hpass` in `scale.c`, or let 1080 stations take an unscaled 1080p output, before the 720p profile runs all day. (4) The soak on the set: 30 minutes of live transcode with channel switches, an app opened mid-run, the helper killed mid-run, phone playback of `?transcode=mobile`. (5) The capture tap: `REQBUFS` fails with ENOENT.

Not tested: a live antenna feed through the child, AC-3 passthrough, preemption by an app, 1080 decoding while Live TV or Marquee holds decoders, and `cpb` free size with Live TV on. Binaries run: arm64 `lumatv-venc` `e45f175d` and `ea012c5c`, deleted from the set afterwards.

## Voice helper reinstalled with the echo canceller on, 2026-11-23 (main 37ed9c82)

Helper `4683577c` -> `2db91857` (both copies; only the helper restarted, standby, compositor and UI untouched), built from main `37ed9c82` against LumaShow `3344928f`. The plugin keeps its pairing and enabled state; the microphone opens at buffer 8192 and the canceller is on with reference `hw:1,2` read at 96 kHz, right channel. After the swap `arecord` on `hw:1,0` had run 2:24 with `hw_ptr` advancing 16 kHz, `aud_dsp_reset_count` stayed 0, `GET /v1/panel/refresher` answered `running:false`, and the Home Assistant entity is now `assist_satellite.living_room_lumatv_voice_bdae31_assist_satellite` (state idle; the area prefix was added since the first install).

Not tested: the echo canceller with the TV playing (the set stayed in standby, where the reference stream is not opened), a spoken wake word, and the silent self-check.

## Voice assistant plugin installed, on and paired, 2026-11-23

Installed from main `fe14bb50` under the TV lock: helper `be4c7d26` -> `4683577c` (both copies), UI `fa86d762` -> `542c9806` (shell client only; compositor, tool and feeder left as they were). The helper was built against LumaShow `3344928f` (`esphome-api`): its keyless gate closed the connection on `DeviceCapabilitiesRequest`, which Home Assistant sends before it sets the key, so the first helper (`100890df`) never paired; the request is now allowed without a key.

The plugin is on for the owner profile and paired. Home Assistant: ESPHome device `LumaTV Voice bdae31` (zeroconf), `assist_satellite.lumatv_voice_bdae31_assist_satellite`, area Living Room, pipeline "Local (Kokoro + Whisper)" as on the Echo Dot; the overlay reports "Following Voice Satellite in Living Room". `plug:media` is the right reply device: a tone to it reached the mixer capture `hw:1,2` on channel 1 only, with the plugin on and off. Self-check (helper.json restored afterwards): heard "Okay Nabu, what time is it?", reply "7:18 AM", 14 to 15 s; the screenshots show the edge glow while listening and the transcript with the reply card. A 3 s `hw:1,0` S24_LE 2 ch capture at 48 kHz with the plugin off: both channels -74.2 dBFS RMS, peak -31.3 dBFS. A 10 minute watch with it on and idle: 30 samples, `aud_dsp_reset_count` 0, no wake or turn, helper worker 2.1 % of one core. The panel refresher endpoint answers (not running).

Not tested: the 120 Hz frame gate with the overlay showing, a spoken wake word at the microphone, and the echo canceller (still off, so loud TV speech can wake it). The set was left in standby with the plugin on.

## Voice assistant plugin merged, not installed, 2026-11-23

The Voice assistant plugin (`docs/plugins/voice-assistant.md`) is on main and off by default; nothing of it is installed on the TV and the TV was not touched. The 33 new helper unit tests (page schema, quiet hours, facts, key file, pairing window, DSP guard, the self-check's refusals, and the plugin switched on and off through `Plugins` without opening the microphone) and `cargo clippy --all-targets -D warnings` pass on a worker. On that worker (which runs as root) nine tests of other modules also fail (`logging`, `fetcher`, `plugins::runner`: ownership and user checks), not compared with a clean main.

To do, in order: (1) cross-build the helper (`helper/build.sh`) and the UI, install from main under the TV lock (`tv-lock.sh with ... tv_install.py`). (2) `aplay -L` on the TV to confirm the reply device; `plug:media` in `PLAYER` (`voice_assistant.rs`) is a guess (`aplay -D media` plays on the TV; the named device is defined in `/etc/asound.conf`). (3) Switch the plugin on (`POST /v1/plugins/voice-assistant/switch` with the approval), press Pair, add the TV in Home Assistant (ESPHome, `192.168.1.242`, port 6055), area Living Room, with the Assist pipeline the Echo Dot uses. (4) Self-check: `voiceAssistant.selftest` true in helper.json, `helper/voice/tests/data/okay_nabu_time.wav` copied to `/var/lib/lumatv/voice-assistant/selftest.wav`, helper restarted, `POST /v1/voice-assistant/selftest`; restore helper.json after. (5) Frame gate at 120 Hz with the overlay showing (`ui.refusals` 0), a 3 s capture with the plugin off (per-channel dBFS, L/R correlation) and ten minutes of watching (A-core CPU, `aud_dsp_reset_count`, false wakes, other audio). Not done: voice search on the mic key shares `hw:1,0` only through `lumavoice::Handle::tap()`. The echo canceller is on (reference `hw:1,2` read as 96 kHz, right channel; measured 2026-11-23, see `docs/plugins/voice-assistant.md`).

## Overnight checks on the accepted boot set, 2026-11-23 (main 1072e871)

Run 02:18 to 02:50 EST on compositor `3cafb86f`, sm `26eca8b5`, UI `3cd50bf5`, helper `422bba96`: the power key woke the set after the pixel refresher had finished (count 636, unchanged after), the Denon was muted and restored (0.5, unmuted), and the set went back to Active Standby from Home. The video check found a picture after 1 s. `gate.sh apps` over 15 passes (15 YouTube and 15 PlxNative launches) had every app foreground within 2 s, alive at 10 s and closed within 15 s with no exit status or crash report, and `/var/lib/lumatv/crash` stayed at 10 entries with no helper panic; the gate still reports FAIL because the YouTube pid lost one compositor connection in passes 4, 5, 9, 10, 11, 13 and 14 (its first connection closes about 6.4 s after launch, as in the 2026-10-29 gate files). RSS in kB at the start, after the soak and after the camera and gate runs: compositor 139840, 143128, 164864; UI 58416, 58400, 67028; helper 28992, 28840, 33208. Captures show Home with 13 tiles, no gap, no receiver or Home Hub tile and the weather card, Settings › Picture's labels, and Apps with the LG Content Store row; `/v1/privacy/menu` answered in 0.088 to 0.108 s (five calls) and the Privacy page was filled in a capture about 0.3 s after opening. Input held 1.6 s (`ctl remote 241 press`, then `release`) showed LumaTV's picker once, at the press, and launched nothing (Home stayed in front, only its window mapped). The camera grid (10 cameras, Gym offline) and the Bird and Office full views drew live pictures, and Home key 773 left them. At 120 Hz, 3 cycles each: settings-scroll dropped 2 of 2256 flips (first frame 10.4 ms), then 0 of 1514 with one marker lost (windows 2/3, so it fails), then 1 of 2271 in an added run (12.3 ms), p90 render 2.4 ms in all three; apps-grid passed with 0 of 732 dropped (first frame 23.6 ms, p90 render 1.4 ms), against 1 dropped before; the refresh is back on auto. Untested: a physical long press of Input, the UI's own draw time for Privacy, GeForce NOW (not installed), video apps and camera pop-ups under load. Receipts: `cody-data-scratch/18172b987bff/overnight-20261123/`.

Helper `422bba96` -> `be4c7d26` and UI `3cd50bf5` -> `fa86d762` were installed live at 03:03 EST from a clean worktree of main `b686b3c6` (compositor `3cafb86f` untouched, no restart): the Audio passthrough plugin is now in the helper and installed OFF (plugin list state `off`, route reads "Switched off"); the UI reconnected with Home in front and the set was left on at Home.

## Home Hub removed, 2026-11-23 (main b2ae1b3e)

Compositor `cf524489` -> `b9dcf75a` (with `lib/x1heapshim.so` `55c9aa5f` -> `9cc30c55`) is staged on the TV, not restarted, and applies at the next boot: holding Input opens LumaTV's input picker instead of LG's Home Hub. The Home Hub tile is hidden from the dock and Apps through `apps.hidden` in `theme/theme.json` and both profiles (backups `/var/lib/lumatv/backups/*.pre-hidehub`); its background agent is cancelled by declutter's `lgextras` group.

UI `0d9068fa` -> `394496ce` and helper `32081d2c` -> `548ffd0e` were installed live from a clean worktree of main `92839bc5` (the staged compositor is untouched; its manifest holds no UI, so the boot apply leaves this UI in place): the dock closes up when a tile is hidden or removed, where before a tile that moved onto a removed neighbour's key vanished and left a hole; the capture after the swap shows 13 tiles with Prime Video and no gap, and the privacy menu answers in 0.11 s.

Staged for next boot, not running (main `1072e871`, 2026-11-23): the earlier staged compositor set was discarded and replaced by one boot-only set (271 files, set `cd4f5fef`) that applies the compositor `cf524489` -> `3cafb86f` (supersedes `b9dcf75a`; adds the core-dump and data-directory bounds), `lumatv-sm` `65f6ca69` -> `26eca8b5`, `lib/x1heapshim.so` `55c9aa5f` -> `2abb40a6`, the feeder `d9194794` -> `c5f4f384` (libavcodec `389d6f76` -> `b9ccec7b`, libavutil `be345d79` -> `7547b4f5`), UI `394496ce` -> `3cd50bf5` and helper `548ffd0e` -> `422bba96` (both copies); `tools/lumatv` `c5d33779` -> `666d8153` was replaced at once. Nothing restarted (compositor, UI and helper pids unchanged). `bin/lumatv-ui.marquee-half-previous` (42 MB) is not removed by the apply and stays in `bundle.manifest`, which is rebuilt from `bin/` and `lib/`; it needs a removal at cutover time. Confirm after the boot with `tools/lumatv staged accept` (panel on, Home in front, no game).

The set was applied by a plain `reboot` at 01:53 EST and accepted at 01:57 (`staged accept`: the video check found a picture; the first try about a minute after boot was not yet settled). Running: compositor `3cafb86f`, sm `26eca8b5`, UI `3cd50bf5`, `lib/x1heapshim.so` `2abb40a6`, helper `422bba96`. LG showed its screen-restoration prompt on that boot because the pixel refresher was due; the overnight checks stopped there so the panel could go to standby and run it. The soak, captures, camera views and 120 Hz gate repeats on this build were not run.

## Apps-grid frame fixes installed, 2026-11-22 (main 7fd12f38)

Compositor `33af43c8` -> `cf524489` and UI `a9954312` -> `7edc0b0e` (helper unchanged), built from a clean worktree of `7fd12f38` (draw-on-arrival `c282b983`, lighter wallpaper scrim plates `7fd12f38`, input-picker fix `d8f2f1a6`) and applied live by `tv_install.py --now`; its video check passed. `apps-grid` at 120 Hz, 3 cycles, `gate.py` after `gate.sh refresh 120`: `arrival off` 3 dropped and 3 bursts over 20 ms over 1287 flips, first frame 21.9 ms; `arrival on` 1 dropped and 1 burst over 20 ms over 1293 flips, first frame 16.8 ms (previous baseline: 3 dropped over about 1290 flips). Both runs still miss the gate's zero-drop bar. Arrival is left on and the refresh is back on auto.

## On-set quick checks, 2026-11-22 (main 9232f9b5)

Run on the set at 120 Hz with helper `32081d2c`, UI `29d246f9` and compositor `33af43c8` (the test bundle's compositor hash matched the installed one), `gate.py` from `docs/research/perf` after `gate.sh refresh 120`, handed back to auto afterwards. Settings: one run of `settings-scroll,quick --cycles 3` passed with 0 dropped frames over 2082 flips (first frame 17.9 ms) and 0 for the quick panel (first frame 22.7 ms, burst end 131 ms); the planned two further runs were cut for time. Home D-pad: 0 dropped over 658 flips (first frame 14.6 ms). Apps grid: first frame 21.8 ms, p90 render 1.48 ms, but 3 dropped frames (3 bursts over 20 ms, none kernel-caused) over 1289 flips, so that surface fails; the run hit its 500 s limit before the switcher and Home widgets, which stay untested. Captures of Home, Settings › Picture (the RTINGS chips are no longer cut) and the Apps screen with the LG Content Store row show no missing tiles or wrong colours; the only defect seen is the third Home camera card (the Back light) cut at the row's right edge, its name reading "Back [". The cameras grid showed a picture on Backyard, Back Door, Front Door, Plant Room, Bird, Tool Room and Office and "Offline" on the Gym camera; Backyard's full view showed a picture, but Bird's and Office's full views were not checked (the key sequence fell through to Home's dock and started GeForce NOW and Sendspin Cinema, game mode closed Marquee, which was relaunched and left in the background). Plant Room was online, so its offline state is untested. Receipts: `gate1.json`, `gate1.log`, `gate4.log` and the captures in the chat's scratch folder `quickchecks-20261122`. A second run on the same build (20:55-21:09 EST) gave the switcher 0 dropped frames, Home widgets 1 dropped over 1887 flips and the Apps grid 3 dropped over 1290 flips (first frame 18.5 ms) again, every drop on the first full-screen frame of the library opening; Settings was not repeated, Bird's and Office's full camera views were not run, and nothing from either run is installed (receipts in `quickchecks-20261122/run2`).

## Profile OLED brightness learning installed, 2026-11-22 (main 34cb02b4, 19:5x EST)

Helper `75c2b611` → `32081d2c` and UI `b6e115b3` → `29d246f9` went live with the input-picker device test, built from main 34cb02b4, which carries the brightness fix of a007cb1a; the compositor was untouched and the video check found a picture. That install discarded the boot-only set staged earlier for this fix (helper `4e92fc23`, UI `3cde477a`, main a007cb1a), which replaced a first staged helper `8c8f6783` (main 454c72e7) in which a value left above the limit for 5 s on the way to a lower one raised the profile's limit for good. Afterwards `autobright` reported `profile` `nitin`, `active` true, `learned` 0 (the new per-profile file starts empty; the legacy global file is kept), ceiling 50, target 33 at 3 lux. Live learning and fewer manual corrections have not been verified on the set. Receipts: `cody-data-scratch/18172b987bff/oled-learning-20261122/` and its `v2/`.

The owner's Home wallpaper moved from the default 10 fps to 30 fps (`theme.wallpaperMotion.fps`) at 19:11 EST; measured on 2026-11-21 at 30 fps: GPU 17.8 %, compositor 9.3 % of a core.

## Picture preferences, Quick Settings and Multi Link installed, 2026-11-22 (main d3d4d6fd)

Helper `e6dc3ace` → `75c2b611`; UI `b99c360c` → `b6e115b3`. Home was ready after 1 s without restarting the compositor. At handover Multi Link reported `enabled:false`, `active:false` and the Plex host route still used `wlan0`. The new brightness learning, video-app picture mode and Quick Settings layout were installed but not exercised in this check. Receipt: `cody-data-scratch/18172b987bff/lumatv-batch-20261122/joint-runtime-install.txt`.

Multi Link remained enabled after the joint Marquee `ca33f3bdf` test. Marquee proved both links and used them together for a Dolby Vision 4K direct play. Combined receive rates were 144.7 and 105.8 Mbit/s in two 10 s windows and 97.1 Mbit/s over 226 s. Four minutes of steady playback had no buffering; three seeks held for 1.00–1.33 s each. Marquee reported eight stalled Ethernet requests and one Wi-Fi stall; neither interface's carrier-change count advanced. The samples do not establish the cause. Home was left in front, controls on Ethernet. Receipt: `/data/home/tmp/marquee-multilink-20261122/RESULTS.txt`. Audio, whole-film playback, physical link loss and standby recovery were not tested.

Multi Link was switched off at about 07:00 EST after Marquee's 06:55 retest: following a seek, *Backrooms* held at Buffering three times for 15 s, with 12 stalled requests and 9–29 Mbit/s fills; the single-Wi-Fi Plex route had played cleanly from 22:20 to 02:50. No playback was active at the switch. The status reports `enabled:false`, `active:false`, reason `Off`; the routes and the `eth0`/`wlan0`/`all`/`default` ARP and reverse-path values match the pre-enable capture, including `192.168.5.10 via 192.168.1.1 dev wlan0 src 192.168.1.180`. It stays off until Marquee's downloader passes again. Receipts: `cody-data-scratch/18172b987bff/lumatv-batch-20261122/net-restored.txt`, `/data/home/tmp/marquee-update17-20261122/`.

## Wallpaper ceiling removed, 2026-11-21 (main 67220627, 19:5x EST)

Installed compositor `33af43c8` (replaces f9decb18) and ui `b99c360c` (replaces 96dd76a5); helper `e6dc3ace` and sm `65f6ca69` unchanged. Video check: picture after 1 s. Idle Home, 20 s windows: still wallpaper 11.5 flips/s, GPU 2.0 %, compositor 3.2 %; 60 fps 59.9 flips/s, GPU 36.6 %, compositor 15.5 %, the same as the ceiling-off run before it.

## UI engine on the panel's real refresh installed, 2026-11-21 (main 1dc20856, 19:2x EST)

Installed compositor `f9decb18` (replaces 5254e676) and ui `96dd76a5` (replaces 3ef55429); helper `e6dc3ace` and sm `65f6ca69` unchanged. Video check: picture after 1 s. The engine had counted in 60 Hz refreshes while Home drives the panel at 120 Hz, so a 60 fps wallpaper step asked for every refresh. Idle Home, owner's theme, 20 s windows, `ctl status` `ui.refreshMs` 8.33:

| Wallpaper | Flips/s | GPU busy | Compositor CPU |
|---|---|---|---|
| still | 12.1 (was 60.2) | 2.2 % (was 6.8) | 3.5 % (was 13.3) |
| 15 fps | 15.4 (was 73.2) | 9.3 % (was 27.5) | 5.2 % |
| 30 fps | 30.2 (was 77.5) | 17.8 % (was 40.1) | 9.3 % |
| 60 fps | 60.1 (was 119.9) | 35.0 % (was 61.9; 75.5 this morning) | 17.1 % |

At 60 fps `ctl ceiling off` gave GPU 36.7 % and compositor CPU 15.4 %, so the ceiling (8.3 MB of GPU memory) is being removed; `ctl merge off` changed nothing measurable (35.2 %) with no rain on the weather card.

## Shared wallpaper clock and letterbox picture fix installed, 2026-11-21 (main 5d04d355, 18:4x EST)

Installed: compositor `5254e676` (replaces a3acd46a), ui `3ef55429` (replaces 655ab295), both built at f86f12b5 (no compositor or rustui change since), and helper `e6dc3ace` (main 39dd2be2, replaces 76f0d68a); sm `65f6ca69` unchanged. Video check: picture after 1 s. A 2:1 film letterboxed by Marquee (3840x1920, `fullScreen` false) had kept the ui slot's Eco mode; it now counts as full-screen video. Idle Home, 20 s windows, GPU busy / flips a second at wallpaper fps 0/10/15/30/60: 6.8/60.2, 21.0/65.3, 27.5/73.2, 40.1/77.5, 61.9/119.9; the shared clock did not merge steps into existing frames at fps 60, and an idle Home flips 60 times a second with the wallpaper still. Untested on the set: the letterbox switch during a film.

## Dolby Vision room mode, power-alert text, left profile pill and the wallpaper ceiling installed, 2026-11-21 (main 3eda58aa, 15:5x EST)

Installed over Netflix with the owner's leave: compositor `a3acd46a` (replaces 7addcfd1), ui `655ab295` (replaces e0c6ed46), helper `76f0d68a` (replaces a32da0f4); sm `65f6ca69` unchanged. Video check: picture after 1 s. Profile `nitin` set to `layout.statusBar.profile` `left`; a capture shows the pill at the left end and the buttons at the right. The ceiling brought no GPU gain on the set (idle Home, owner's theme, 20 s windows; GPU busy at 10/15/30/60 fps: 25.7/34.0/46.4/70.1 % against 24.8/33.2/49.6/75.5 % before) although the host count fell from 108 to about 44 layers a step; the cause is open. Untested on the set: the Dolby Vision room choice and the power-warning text.

## Passthrough, receiver page and auto brightness installed, 2026-11-21 (main e34e23bc, 14:25 EST)

Installed by the standard path: ui `e0c6ed46` (replaces df0e6da2) and helper `a32da0f4` (replaces 33fa3f1f); compositor `7addcfd1` and sm `65f6ca69` unchanged. Netflix was in front when the install started and the cutover returned the set to Home; whether it was playing is unknown. `/var/log/dbg-log` holds no `SET_MERGE_FAIL` after install. Accepted by the owner on the set at 14:36: Passthrough holds across input change and standby, the receiver page on Live TV is steady and usable, auto brightness ramps smoothly with a lamp, and the full-card rain and Apps tile look right. Untested: Passthrough across a reboot and the HDR pause.

## Full-card rain and Apps tile without LG art installed, 2026-11-21 (main 02ab490f, 13:55 EST)

Installed ui `df0e6da2` (replaces 28518604) by the standard path; video check found a picture. Bridge 0.2.10 (lumashow-scrypted main 371fd57) was deployed to Scrypted at 13:32 and the owner confirmed Backyard pause and resume. Rain frame cost on the set is unmeasured.

## Apps tile and LG Content Store row, game-mode measures installed, 2026-11-21 (main 28c54aff, 13:12 EST)

Installed with the screen on, no media pipeline, standard path: ui `28518604` (replaces c6416fe1) and helper `33fa3f1f` (main 114720ff, replaces 48916c12); compositor `7addcfd1` and sm `65f6ca69` unchanged. Video check: picture after 1 s. The dock's Apps tile is theme glass with an accent dot grid; `com.webos.app.discovery` left the Apps tiles for a "LG Content Store" rail row. Native store Phase 0 (install and remove of `com.masterclass.lg` through `appInstallService/install` as root) passed: `docs/research/native-store.md`. Untested on screen: the tile, the rail row, game-mode step fields.

## Commit thread, theme roles, picture labels and camera resume installed, 2026-11-21 (main 6b263386, 12:32 EST)

Installed with the screen on Home after the owner left GeForce NOW, no media pipeline, by the standard path (`cutover.sh disable/install/probe/enable`, helper staged in `payload/helper/`): compositor `7addcfd1` (replaces 36462095), ui `c6416fe1` (replaces ca95dbb5), helper `48916c12` (replaces b382a586; backups kept); sm `65f6ca69` unchanged. Video check: picture after 1 s, both before and after enable. The compositor's `lumatv-commit` thread runs SCHED_FIFO 21 beside the loop's FIFO 20. Bridge 0.2.10 (lumashow-scrypted main 371fd57), which the camera resume fix needs for H.265-only sources, is not deployed. Untested on the set: the 120 Hz Settings gate, the theme roles and picture labels on screen, and Backyard resume.

## Rust gateway seven-day soak: stable, 2026-11-21

From 2026-11-14 12:10 to 2026-11-21 12:05 EST (read-only on the set; the week's helper lines come from the Unraid syslog, `/mnt/user/system/syslog-192.168.1.242.log{.1}`, since the set keeps its own in /tmp). `/var/lib/lumatv/ssgw/crash/` holds only the three records of the 2026-11-14 tests (17:07–17:09 UTC: SIGABRT, missed health checks, give-up); nothing was recorded after 17:10 UTC, and the log has no crash, hang or give-up line. The gateway started 38 times, each a boot, a helper install or the plugin switched back on, and was ready within about a minute of every one of the 22 boots, LG's scheduled reboot of 2026-11-20 16:04 (`rebootByARRegular`) included; the boot hook bound the entry again each time (status `entry: ours`). It served 28 Home Assistant sessions with the stored client. Home Assistant marked `media_player.living_room_tv` unavailable 8 times, 10–41 s each: four Home Assistant restarts, three set boots and one helper install. LG's gateway served only in those start windows: `ssgw-accept` does not record a fallback, so a weekly count does not exist. Resident memory is 1.26 MB (0.8 MB at go-live) and CPU 2 s over the first 39 min after the 11:22 install, none in a 60 s sample; the longest run without a restart was 21 h (2026-11-16 07:51 to 2026-11-17 04:44), so growth over days is unmeasured. It still runs as root because luna-send does not answer the plugin's user. The crash and give-up alerts reaching the owner's phone were confirmed on 2026-11-14. Receipts: `/data/home/tmp/ssgw-soak-20261121/`.

## Weather through LumaShow's weather module, 2026-11-21 (11:18–11:25 EST)

lumashow-ha 0.3.3 (tag v0.3.3, main bdc4fd84) installed in Home Assistant through the Marketplace and Home Assistant restarted (up 11:21:01); "Send a weather entity to the device" switched on for the LumaTV entry, other options unchanged. Helper `b382a586` (main ec9beac8, built in the clean worktree) installed in Active Standby with no media pipeline, replacing e37a3363 (backup kept); healthy, pid 24809. With the screen off the feeds fetch only on request, so `POST /v1/refresh {"what":["weather"]}` was sent: the document came back fresh at 11:24 with lat/lon 33.72/−84.44 (the module's two-decimal `home`, where the token link gives full precision), sunrise 07:15, sunset 17:32 and daily `uvMax`. `/v1/weather/entities` lists `weather.pirate_weather`. The card and weather view on the lit screen and the fallback with the option off are untested.

## Morning acceptance, 2026-11-21 (10:35–11:08 EST; nothing installed)

Checked on the set as installed: compositor 36462095, ui ca95dbb5, helper e37a3363, bridge 0.2.9, memory-manager shim on. Receipts (screenshots, polls, collector logs, gate JSON): `/data/home/tmp/lumatv-morning-20261121/`. The set was woken from Active Standby with `power/powerOn {"reason":"remoteKey"}` (`turnOnScreen` refuses outside "screen off") and returned to Active Standby with `power/powerOff`; the Denon was not touched.

**A, panel care over an idle app: partly as specified.** YouTube was launched and left alone. Its start screen moved until 76 s, so stillness counted from there: at 3.5 min after launch the level was still 1.0 and the offset [0,0]; the shift engaged at 185 s still ([-1,0]), the dim reached 0.99 at about 225 s still, and the saver came up between 302 s and 322 s after launch (about 5.3 min after the last key), before the dim got near its 0.75 target. Back dismissed the saver without reaching YouTube; level 1.0 and offset [0,0] after.

**B, separate picture: pass.** Home runs "LumaTV Vivid" (pictureMode eco). An SDR YouTube video (`aqz-KE-bpKQ`) switched `/v1/picture` to video and pictureMode to filmMaker 2.7 s after its pipeline appeared; Home switched back to eco 3.25 s after the Home key. Cosmetic: the Settings rail reads "Picture Eco" rather than the preset's name, the RTINGS chips are cut ("RTINGS Accu…", "RTINGS Rich…") and the quick panel's Picture mode subtitle is cut ("Each input keeps its…").

**C, pointer standby: read from the logs only.** lginput2 shows `cursorVisibility: STANDBY(2)` at both installs (05:07, 07:08), the cursor coming on with a Settings key at 05:11 (`MRCU[S->AR]`) and going off when the remote was set down at 05:12 (`MRCU[A->SR]`, `CUSTOM_KEY_CURSOR_OFF`). Untested: an arrow key hiding the pointer and the wheel bringing it back, which needs the owner's remote.

**D, memory and game mode: pass.** `mm status` serving lumatv, memchute pid 1904 up since 01:30 with 0 restarts and no fallbacks or give-up. Launch to foreground: Netflix 1880 ms, YouTube 1310 ms, LG browser 2590 ms, Marquee 2000 ms, LumaGame 640 ms. With LumaGame in front, game mode closed Netflix, YouTube and Marquee (47 MB, 2500 ms), paused the feeds, reclaimed Home's and the browser's groups (56 MB, 1091 ms), then compact and drop caches (0 MB). Home key to Home in front 320 ms; game mode off 5.45 s later (the 5 s exit delay). Weather and news refreshed on their 15-min schedule at 11:06:51.

**E, Settings frame gate at 120 Hz: fail.** Three runs of `gate.py --surfaces settings-scroll,quick --refresh 120 --cycles 3`. First frames pass (settings-scroll 8.9–12.0 ms, quick 20.0–23.2 ms), rss growth 0, log errors 0. Each run had one dropped frame: run 1 in the first quick open (also the one frame over 20 ms in its burst), runs 2 and 3 in settings-scroll. Refresh went back to auto after. The test bundle's `/tmp/lumatv/lib/ld-linux-aarch64.so.1` had lost its exec bit, which fails `gate.sh refresh` until it is `chmod 755`.

**F, cameras: pass with one fault.** Front Door lists native 1920x2560, balanced 672x896, light 480x640. Plant Room plays in the full view (h264 2688x1520 native); it was online, so playing while marked offline stays untested. A recording 10 s behind live ran dry and handed to live in 262 ms on the helper (250 ms without a picture, then the prebuffered live session in 12 ms on the same window). Fault: pausing Backyard live and pressing OK again starts a recording session 0.94 s after the key, with a black (not grey) picture for at least 1.1 s, resuming about 4 s before the held frame; 1.7 s later it fails with "the stream ran behind and did not catch up" and falls back to live.

## ScryptedBridge 0.2.9 and the camera fixes, 2026-11-21 (bridge 8684051 deployed 06:59 EST; lumaglass 6a6137b4 installed 07:10 EST in Active Standby, with the owner's approval)

Bridge 0.2.9 (lumashow-scrypted main 8684051; `out/plugin.zip` `23413a98b6a55dd9394d0cb5d23f8784ab8c9b746bb83f39aabafdef9f20394d`) was deployed with `npm run scrypted-deploy 192.168.1.69`. It carries the 0.2.8 changes:

- camera tick lists apply at once;
- a camera Scrypted marks offline is tried before it is called offline;
- listed stream sizes are Rebroadcast's detected ones.

It also adds the key-picture gate on recording encodes.

On the set:

- helper `e37a3363b5d475711d7316c793574da731fb6b370dd8e845b961f56ddfc096d8` (replaces 913327d9; pids 12654/12655)
- ui `ca95dbb55141f68b241263d72880d705e519982570109668cfcd4d35343aeee2` (replaces 73afc667)

The compositor (36462095) is unchanged. The cutover enable left it live and persistent; the video check was skipped because the panel is off.

Untested:

- ticks persisting on the bridge's settings page
- Plant Room playing while marked offline
- Front Door listed as 480x640/672x896: the helper's camera list was last read while the set slept and still shows the declared sizes
- the first pop-up speed after a helper restart
- the Backyard resume with no grey start after a plugin restart
- the hand-off to live about 0.7 s after a recording runs dry

Rollback: `/data/agent/cody-data-scratch/18172b987bff/backup/lumatv-helper-913327d9` and `lumatv-ui-73afc667`, and bridge 0.2.7 (66db109) redeployed from lumashow-scrypted.

## Pointer standby fix, preset fixes, auto brightness and the Settings speed-up, 2026-11-21 (main 4d70bc1a, installed 05:07 EST)

Installed with Netflix in front but nothing playing (no VDEC pipeline), under the owner's standing install-now rule; `tv-lock` was overridden with `PLX_TV_IN_USE_OK=1`.

- compositor `36462095811e2c14e379a049554749a92adfc3cc50fe6d59f257df4ab4f53e7d` (ad261eae: a hidden pointer is reported to lginput2 as standby, and the 7e42a5f6 delay is reverted; replaces d71629f6)
- ui `73afc667b2b2e13fbc455c48645337a56f55a66975b24cb01ea8e1fb1d31dee1` (presets and modes in title case, Left/Right visits every picture entry, the auto-brightness tile and row, kept hint glyphs and icon tinting; replaces 32762690)
- helper `913327d9135b673a88ff0223dc2e093e062f5ae19a85e08c0294733ca7a2d213` (autobright, off; preset names; replaces 39dfbbb8, pids 17104/17105)

All three were built from a clean worktree of main. The cutover enable left the compositor live and persistent, and the video check found a picture after 1 s. `/v1/picture` names the presets "RTINGS Accurate", "RTINGS Richer Color" and "LumaTV Vivid", `/v1/autobright` reports `on:false`, and `mm status` still has LumaTV's memory manager serving.

Untested on the set:

- the pointer after an arrow-key hide and a wheel turn (expect `STANDBY(2)`, `MRCU[A->S]`, then `CUSTOM_KEY_CURSOR_ON` and the pointer at the centre following the remote)
- the stepper
- auto brightness switched on
- the Settings frame gate

Rollback is in `/data/agent/cody-data-scratch/18172b987bff/backup/`: `lumatv-helper-39dfbbb8`, `lumatv-ui-32762690` and `lumatv-compositor-cb605100`. d71629f6 was not kept; cb605100 is the last known-good compositor.

## Wheel-shown pointer fix, 2026-11-21 (main 7e42a5f6, installed 02:00 EST with the TV on, at the owner's request)

The owner reproduced a pointer that would not move. He hid the pointer with the arrow keys, then brought it back with the scroll wheel. A pointer sampler (`compositor ctl status`) recorded 1 motion in 10 s after the wheel brought it back, against hundreds per 3 s after a shake, and lginput2 sent no CURSOR_ON. The compositor now tells lginput2 that a wheel-shown pointer is visible 150 ms later, once lginput2 has handled the notch.

Installed compositor `d71629f65a4db43ec79795d91df0c48f617d2882cd87954953cd0ff50d82d8c7` (replaces cb605100); ui 32762690 and sm 65f6ca69 are unchanged. The cutover enable left the compositor live and persistent, and the video check found a picture after 1 s. On the set, the next wheel-wake should log `CUSTOM_KEY_CURSOR_ON` and `motions` should rise; this is not yet checked. Rollback: `/data/agent/cody-data-scratch/18172b987bff/backup/lumatv-compositor-cb605100`.

## Picture presets, saver sound and the memory manager staged, 2026-11-21 (main 6b91e348, installed 01:27 EST with the TV on, at the owner's request)

Installed with Marquee playing video (the owner said to install anyway):

- helper `39dfbbb87c671b0d821d871d13a37ce7b5ac98e7f36d24cd34ff711e2531545f` (replaces a4a6bf5b; pids 26062/26063, healthy)
- ui `327626900ff165dece5427f3e8e27555bb5e71c722318aa191de3e18aceb8133` (replaces eb4deeb4)
- the memory-manager shim `payload/mm/lumatv-mm` `a2eb4fd7`, staged off
- `tools/lumatv` `bdfa2f27`, `tools/mm.sh`, `tools/autostart.sh` `680d1e69`

The compositor (cb605100) and sm (65f6ca69) are unchanged. The cutover ran disable, install, probe and enable; enable left LumaTV's compositor live and persistent, and the video check found a picture after 1 s. `lumatv mm status`: `enabled:false, serving:lg, shim:true`.

With Home in front, `/v1/picture` reports slot `ui` in Eco (preset LumaTV vivid), slot `video` in Filmmaker, and separate picture on. `dbg-log` shows Eco at OLED brightness 75, the owner's level.

Untested on the set: switching to Filmmaker and back during SDR playback, the presets in Quick Settings and Settings, and standby held while sound plays.

At 01:29, at the owner's word ("I want this finished up"), `lumatv mm on` bound the shim, and `mm status` reports `enabled:true, bin:ours, serving:lumatv`. `getCurrentMemState` answers `normal`, with 1141 MB usable. A browser launch through SAM answered in 50 ms and the browser came to the front; Home launched back. Two log lines are expected:

- LG's memchute logged a duplicate-name refusal at 06:29:04 UTC, during the swap.
- emmcd lost its `getEFS` subscription, since LG's flash swap is dropped on purpose.

Not yet run: the low-memory close order, the crash fallback and three-failure give-up, reboot, and game mode under the shim. `lumatv mm off` restores LG's memchute.

The engine restart at 00:51 wiped `/tmp/cs/18172b987bff`, so the earlier rollback copies listed above are gone. Rollback for this install is in `/data/agent/cody-data-scratch/18172b987bff/backup/`: `lumatv-helper-a4a6bf5b`, `lumatv-ui-eb4deeb4`, `lumatv-compositor-cb605100`, `lumatv-adb11696` (`tools/lumatv`) and `autostart.sh-6dd9e7d3`.

## Video check no longer switches the picture mode, 2026-11-21 (main 197a1b9d, installed 00:14 EST)

Every `video-check` switched the set from Filmmaker Mode to Game Optimizer (backlight 75 → 90) for about 2 s: the NDL load tells the TV that the clip is a game. Three such flips showed in `/var/log/dbg-log` during the game-mode install (00:10:38, 00:11:35 and 00:11:49). The check now plays through the ES player (`--pipe es`), and the picture mode stays Filmmaker. Installed `tools/compositor.sh` `8de47c76446110941def034ac6be4a95a18e8514a94e267b195c4aa31eeb817d`, replacing a51ef9f6, and `video-check` found a picture after 1 s. Rollback: `/tmp/cs/18172b987bff/app-snapshot/backup/compositor.sh-a51ef9f6`.

## Game mode installed, 2026-11-21 (main f03c5fdb, installed 00:11 EST with the TV on, at the owner's request)

Helper `a4a6bf5bbdda649ab553bf4333b193ae9da9d8317754b177706f5cd5aeb5c6be` (replaces 6789b3eb; pids 21220/21221) and ui `eb4deeb4aa6565a35acc7c1244405ffeba2ef81bc27630fc4d35e23afcaad61c` (replaces 7b4530fb). The compositor (cb605100) and sm (65f6ca69) are unchanged. Marquee was in front during the install; the cutover's recovery brought Home to the front. `video-check` found a picture after 1 s, and the compositor is live and persistent with 0 failures. `GET /v1/gamemode` answers `switch:true, on:false`. Untested on the TV: entry with LumaGame in front and apps in the background, MB freed per step, feeds paused and resumed, and the time back to Home. Rollback: `/tmp/cs/18172b987bff/app-snapshot/backup/lumatv-helper-6789b3eb` and `lumatv-ui-7b4530fb`.

## Foreground priority installed, 2026-11-20 (main d34aef82, installed 23:31 EST with the TV on, at the owner's request)

Helper `6789b3eb280914008d40f1d542a208e783625f16bcd6a4c59340c626ccaec0b4` (replaces 2507abda; pids 3491/3492, healthy), built from the committed tree. With Home in front and Netflix in the background, topic `app_priority` reported Netflix `cached`, and the process read `oom_score_adj` 900 in `cpu,cpuacct:/lumatv-background` (`cpu.shares` 52) with a memory soft limit of 0. It stayed `THAWED`: Netflix is on memchute's kept list, which the policy leaves unfrozen. Memory PSI was 0 and MemAvailable 950 MB. Freeze, thaw on relaunch, a pressure close and the restore on `lumatv helper stop` are untested on the TV. Rollback: `/tmp/cs/18172b987bff/app-snapshot/backup/lumatv-helper-2507abda`.

## Helper memory trimmed, 2026-11-20 (main 59df91b6, installed 21:58 EST with the TV on, at the owner's request)

At 21:11 the helper held 49 MB (44 MB anon) after 5 h 15 min: 24.5 MB in the hub's 256-event replay ring, each event kept as a `serde_json::Value` about 8× its text, with On Home republished every 10 s for an `at` nothing reads (98 copies, 19.5 MB); about 7.6 MB of freed but unreturned heap; the guide 7.3 MB (14,800 programmes, 1.4 MB of spare capacity). Events are now kept as raw JSON text (answers byte-identical), an `at`-only On Home change is not an event, and the guide shrinks its tables after a rebuild. A two-hour host replay of the TV's mix under musl's allocator: 32.8 MB → 5.8 MB. Installed helper `2507abda5c71465091367bb7ac67110836990fc83be0ba3583da0bbbc45c3653` (replaces b9686eba; pids 22831/22832, healthy); 20 s after start the worker read 18.9 MB RSS (13.9 MB anon, 5.0 MB file), and at 22:45 after 58 min 20.4 MB RSS (14.7 MB anon, 5.7 MB file), against 49 MB / 44 MB anon before. Rollback: `/tmp/cs/18172b987bff/app-snapshot/backup/lumatv-helper-b9686eba`.

## SSH key login lost after the 2026-11-20 16:05 reboot

After the set's reboot at about 16:05 EST, `/home/root/.ssh/` was gone, so dropbear refused this server's key and `tv-ssh` fell back to the password. At 19:55 `/home/root/.ssh/authorized_keys` (0600) was re-created with `/data/home/.ssh/id_ed25519.pub` and key login works again. What removed the directory is not known. LumaTV came back by itself: compositor live and persistent, zero failures, ui `7b4530fb` and helper `b9686eba` as installed.

## LumaTV channel number entry on Live TV, 2026-11-18 (main 2c6e0ac2, installed 22:10 EST with the TV on, at the owner's request; unaccepted)

The owner accepted the OK banner (21:33 EST) but found the digits still opened LG's number entry. Digits and the dash (771) on Live TV now open LumaTV's entry strip, styled like the banner, with up to four matching channels; it tunes 2.5 s after the last digit (1.5 s on a single match) or on OK, through the guide's launch, and then shows LumaTV's banner. Up/Down pick a match, Back/Left delete, Guide while typing adds the dash, List opens the guide; the dash at rest opens the guide. "52" lists 52 first, then 5-2. Taken only under the OK banner's conditions; LG's entry stays over its pop-ups and while the shell is not running. Installed compositor `cb605100ac9eedde38e436584963bf83b726041f8cc6c25bd2cf7b9eadcfce03` (replaces 0b861309) and ui `7b4530fb6387281e2934de6268023cc7175a414f11de418fcd774a2318685cca` (replaces 6db46e1b); sm `65f6ca69` and the helper unchanged. With the panel on, `cutover.sh disable` and `enable` both reported a picture; live, persistent, zero failures. Untested on the TV: the entry itself, a held digit (LG's Quick Access), CH+ during entry. Rollback: `/tmp/cs/18172b987bff/app-snapshot/backup/lumatv-compositor-0b861309`, `lumatv-ui-6db46e1b`.

## LumaTV channel banner on Live TV; LG's guide not launched, 2026-11-18 (main cc8fe09b, installed 21:25 EST with the TV on, at the owner's request; banner accepted by the owner 21:33)

OK or a wheel press on Live TV now raises LumaTV's channel strip (number, station, programme, times, progress, Guide and Details) instead of LG's banner (`/tmp/cs/18172b987bff/nitin-shot2.png`), unless an LG pop-up, emergency alert, number entry (3 s) or a LumaTV layer needs the key; Guide, List and the strip's Guide open the Rust guide without launching `com.webos.app.livemenu`. The owner's theme had `banners.own` off (its default), so it was set on (`lumatv theme set '{"banners":{"own":true}}'`; Settings › Inputs › Input banner). LG's periodic preload of livemenu (`requiredMemory` 40) was switched off with `tools/preload.py on` and a payload naming only livemenu (`/var/lib/lumatv/preload-livemenu.json`; `lumatv preload off` restores it from `preload.orig`); the memory saved is not measured. Installed compositor `0b861309d1b3da057eaf9328f5489617def0b190d45099874605c593dab66fc0` (replaces a8bebe46) and ui `6db46e1b630c6d0c3ae6418949dfdf4c40d0de0834d4200a5734e913a757079b` (replaces dd4a54df); sm `65f6ca69` and the helper unchanged. With the panel on, `cutover.sh disable` and `enable` both reported a picture; the compositor is live and persistent with zero failures. Untested on the TV: the strip itself, OK on LG pop-ups and number entry, ChannelDash and the Live TV menu key (still LG's guide, held and closed), LG's guide with the shell stopped. Rollback: `/tmp/cs/18172b987bff/app-snapshot/backup/lumatv-compositor-a8bebe46`, `lumatv-ui-dd4a54df`.

## LG Channels prompt answered while switched off, 2026-11-18 (main 3a3b00b6, installed 20:57 EST with the TV on, at the owner's request)

At 20:42 EST Live TV showed LG's "LG Channels is now available. Do you want to set LG Channels now?" (`/tmp/cs/18172b987bff/nitin-shot.png`) although LumaTV had switched LG Channels off. Live TV's `LgChannelInterfaces.qml` shows it while `channelplus` is off and the DB8 kind `com.webos.app.livetv.channelpluspopup:1` holds no record for the TV's country; only its Yes and No buttons write one, and its two-minute timeout does not. The record No writes (`country` `USA`) was put by hand at 20:47, and the helper now writes it whenever LG Channels is off. Installed helper `b9686eba8dbe2dd28e3c580feca60d0a24f7581e77d416822f474855914c4a2c` (replaces a461882a; pids 28116/28117, healthy); `/v1/lgchannels` reads `disabled` and the record is present. LG's telemetry units (rdxd, remotelogger, crashd, uploadd, contentminer, pushclient and the rest of the lean declutter profile) were confirmed not running. Rollback: `/tmp/cs/18172b987bff/app-snapshot/backup/lumatv-helper-a461882a`.

## AVR-S760H controls in Settings › Sound › Receiver, 2026-11-18 (main 95807ffe, installed 11:25 EST; untested on the TV)

The receiver page gains the S760H's Movie, Music, Game and Pure buttons and twelve sound modes, Quick Select 1–4, subwoofer and per-speaker levels, LFE, dynamic compression, loudness, Dialog Control, subwoofer in Direct/Stereo and Zone 2 mute, each gated by model, mode and signal and confirmed by read-back (`docs/plugins/denon-receiver.md`). Command support comes from Denon's FY21 protocol sheet and the S760H manual; `PSDEH`, `MSAUTO`, `MSQUICK0`, the `PSSWL ON` line, the channels `CV?` lists and the per-signal LFE/DRC/loudness/Dialog Control conditions are unconfirmed on the receiver. Installed in Active Standby: helper `a461882abd7a8394c853780ca6e57390630ccf198893f5eabf65c46c1ad1de04` (replaces e8e2fedf; pids 3326/3336, healthy) and ui `dd4a54df7b80ff2acf35fb1e042e9c855e1d2eafffd6e992b369ab0c0954674a` (replaces 9b4046a9); compositor `a8bebe46` and sm `65f6ca69` unchanged; live, mounted, persistent, zero failures; video check skipped (standby). Nothing was sent to the receiver. Rollback: `/tmp/cs/18172b987bff/app-snapshot/backup/lumatv-helper-e8e2fedf`, `lumatv-ui-9b4046a9`.

## Mute mark in the top right corner over apps; video check without a terminal, 2026-11-18 (main 049a5500, installed 10:48 EST; unaccepted)

Over an app the mark no longer hops between the top corners, where it covered app titles (Marquee Requests, `/data/home/tmp/marquee-midnight-20261118/f-requests.png`). Main 5369a4a0 first put it in the bottom right corner (installed 07:17 EST as ui `7e0767a155d0c717e1a24567e06a0b6d27ea6b1a1ca560400acd3a8b16dd1286`, replacing 2bbf537f), where over Marquee's player controls it sat on the seek bar's end and its "Ends at" time (`/data/home/tmp/marquee-update4-20261118/d-hud-mutemark.png`). Main 049a5500 moves it to the top right: four places 72 px apart at x 1688–1824, y 150–286, under the format badge and below the row of app buttons (Marquee's search pill ends at y 128; Marquee confirmed the band is clear on its Home, Requests and player). It goes to the top left while a panel, the camera pop-up or a card covers those places; over Home it keeps the status bar's row; a mark the owner places in the layout editor is unchanged.

Installed ui `9b4046a906da0f17b948cb4dd7bd5120b00912ad03f13a447aba6213cb0eceb3` (replaces 7e0767a1) in Active Standby; compositor `a8bebe46`, sm `65f6ca69` and the helper unchanged; live, mounted, persistent, zero failures; video check skipped (standby). Run over ssh without a terminal, `cutover.sh disable` and `enable` failed their Home recovery (its `luna-send` calls answer nothing then) and the enable reverted to LG's compositor; `enable` run again with `ssh -tt` finished clean. `cutover.sh` now runs itself again under util-linux `script -q -e` (exit status kept) when it has no terminal on the set; at 10:55 EST a `disable` and `enable` over plain ssh with stdin from `/dev/null` both exited 0 and left the compositor live, persistent, zero failures. Rollback: `/tmp/cs/18172b987bff/app-snapshot/backup/lumatv-ui-7e0767a1`, `lumatv-ui-2bbf537f`.

`luna-send` answers nothing without a controlling terminal, so `lumatv video-check` over a plain ssh read the power state as unknown. Main 92a3fc6e runs its luna calls under `script`'s pty when stdin is not a terminal; installed 06:58 EST as `tools/compositor.sh` `a51ef9f6` (replaces 70deb6e0) and seen reporting Active Standby over ssh with stdin from `/dev/null`.

The 06:47 EST wake after the 00:17–06:15 standby gave a real picture in Marquee, and the badge showed "Dolby Digital+ 5.1" for its episode (`/data/home/tmp/marquee-morning-20261118/w1-b1.png`, `s0-video.png`): the app-decoded audio badge is accepted on the TV.

## Main ede93188 installed in Active Standby, 2026-11-18 05:06 EST (video check skipped; first lit check pending)

Installed ui `2bbf537f9815c38e5e406cdbe62dcbbb96708f2cb14625c32d62943fe9f08b91` (replaces 3d3fcce3), helper `e8e2fedf87b468b07e86bd241903615ad0eb42dbf3c400d97084b3a1f75fed69` (replaces cf202dd2), `tools/lumatv` `adb11696` (replaces fe58d9db), `tools/compositor.sh` `70deb6e0` (replaces 921b8988; `lumatv video-check` sources it) and `payload/feeder/check.h264` `4e2f3089` (new, under the app's `payload/feeder/`). Compositor `a8bebe46`, sm `65f6ca69`, camera feeder `d9194794`, decoder libraries `389d6f76`/`be345d79`, ssgw, beszel and the other shipped scripts unchanged. The UI carries the app-decoded audio badge (31463948); the helper its `media.audio` topic. Built locally from the published commit; the helper from `helper/build.sh`, the ui with `cargo zigbuild`.

The set stayed in Active Standby throughout, with no Wake-on-LAN. The cutover ended live, mounted and enabled with zero failures, the helper healthy (pid 9076) and the lease released. The video check ran in `cutover.sh disable`, `enable` and `lumatv video-check` and reported `skipped` each time (it needs the panel on), so the first lit check is still pending. The badge for app-decoded audio is unaccepted on the TV. Rollback copies: `/tmp/cs/18172b987bff/app-snapshot/backup/` (`lumatv-ui-3d3fcce3`, `lumatv-helper-cf202dd2`, `lumatv-fe58d9db`, `compositor.sh-921b8988`). Receipts: `app-snapshot/morning-helper.json`, `morning-ui.json`, `cutover-*.log`.

## Black video after the 2026-11-17 install (cause not reproduced; install video check in source)

From 20:07 EST video was black in every app: LumaGame's 4K120 HEVC stream had 1696 units fed, 1692 accepted and no decoder error, LG's capture service refused the video plane (`REFUSED_NO_SIGNAL`), and the reboot at 20:35 restored the picture. It began before the 20:00 cutover. Every playback capture of Marquee's check from 18:49:36 to 18:59 (two titles, many positions; `/data/home/tmp/marquee-batch-check-20261117/p1.png` onward, `bk-contact.png`) is black behind its controls while its player reported the picture playing. Those captures call `executeOneShot` without `method`, and that default includes the video plane: at 23:02, with YouTube's masthead video playing, a no-method capture and a `DISPLAY` capture a second apart match pixel for pixel in the interface and differ only where the video moves (`/tmp/cs/18172b987bff/novideo/tmp/lumatv/out/hwplanes/nomethod.png`, `dispm.png`). The same Marquee build played after the reboot. No video was seen between the boot at 10:44 (after the 10:16 cutover in Active Standby) and 18:49: the measurements at 14:29–14:36 played none, LumaGame was installed at 16:10 and 18:05, and the set woke from standby at 18:45. LumaTV's compositor a8bebe46 was live throughout, and is live with working video now.

On the boot of 20:36 nothing brought it back (22:47–23:18 EST): YouTube, Marquee and the camera feeder's NDL path (LumaGame's) kept their picture after cutovers with Marquee in the background after playing, with YouTube playing, after a LumaGame launch and close, and after a LumaGame–Home–LumaGame round, Active Standby and wake; each idle state after had no decoder left connected. Not tried: a boot into standby (the set would then need Wake-on-LAN), a standby of hours, and anything while the fault was live, so which daemon holds it is unknown.

`cutover.sh enable` and `disable` now end with a video check (`tools/compositor.sh comp_video_check`): the 184 KB clip `payload/feeder/check.h264` through the installed camera feeder for the app in front, claimed as `org.nphil.lumatv.videocheck` under LumaTV's compositor, then `main.p0` (`connect_src=VDEC`, `mute=0`), display window 0 (unmuted, an active size) and a 320×180 VIDEO capture. Exit 12 keeps the switch and names a reboot; `tools/lumatv video-check` is the same check for app installs. On the TV the check connected after 1 s and passed under both compositors, also as the new `cutover.sh` ran `disable` and `enable` from `/tmp/lumatv`; the failure branch is covered by host tests only.

The set was left at Home with LumaTV's compositor live, persistent and without failures; installed hashes unchanged (compositor a8bebe46, ui 3d3fcce3, sm 65f6ca69, feeder d9194794, helper cf202dd2, decoder libraries 389d6f76/be345d79); lease released. Receipts: `/tmp/cs/18172b987bff/novideo/` (`tvlog.txt`, `caps/`, cutover logs, `tmp/nv/` readings).

## Liquid glass refinements, 2026-11-17 (main 54875f81, installed 10:18 EST; lean revised by 6fe3ae72, installed 20:01 EST; unaccepted)

Installed compositor `a8bebe4619d3658e36a9255fae512ad02c7a35180a80c5cf17ceead6ec137eb3` and ui `83bbea8fddb82627503c483e37d4cc3ef8847ecd26e518d32659110ad845740b`; sm `65f6ca69`, helper, feeder and decoder libraries unchanged. Liquid card glass gains a prism fringe in its bevel, an edge line lit by the backdrop's hue and brightness, and a lean of focus moves (6 px times glass strength, capped at 2.5 % of the shorter side). The owner's theme uses Liquid at default strength, so all three are live. Installed in Active Standby; the cutover finished live, mounted and enabled with zero failures, and the lease was released.

The owner found the 6 px lean with the outgoing tile pulled along too much wobble. Main 6fe3ae72 leans only the incoming tile, by 3 px times glass strength; installed at 20:01 EST at the owner's request with the TV on at Home, as ui `3d3fcce3b3881f18fef06fef40a648020e30a8a888c5117b6e1cce1cb9758365` (compositor `a8bebe46` and sm unchanged). The cutover finished live, mounted and enabled with zero failures, Home in front, and the lease was released. The revised lean's feel is unconfirmed. Rollback: `/tmp/cs/18172b987bff/app-snapshot/backup/lumatv-ui-83bbea8f`.

Measured on the TV at 14:29–14:36 EST in an owner-approved on-screen window (receiver untouched):

- Idle Home under Liquid, 60 s: compositor 1.91 % + UI 0.40 % = 2.31 % of a core (target 8; 6.10 % on 2026-11-07 under Liquid), 10.0 flips a second, Mali 4.8 % busy, every idle check passed.
- 120 Hz gate (`docs/research/perf/gate.py`, 3 cycles): home-sweep (held keys) passed with 0 dropped over 653 flips and a 17 ms first frame. home-dpad failed as before this change: 3 dropped over 832 flips and a 72.9 ms first frame (346 ms in the earlier gate list); render p50 0.65–0.70 ms and max 3.8 ms against the 8.3 ms refresh, and the 35 late frames were not GPU-bound. The first attempt was refused by the gate's own precondition (DE2VSYNC 178 a second right after `refresh 120`); the rerun met it.
- `ui.refusals` 0 and no `compositor refused:` or `scene is full` lines; the TV had been up 3.7 h, so the window starts after its last restart.
- A capture of Home shows the rims drawn cleanly; over the owner's dark wallpaper the fringe is faint. The lean's feel at the remote is untested.

Snapshot continuity on the same build: LumaGame menu → Home → LumaGame → Home recorded 1 snapshot (8,294,400 bytes of the 24 MiB budget), 2 launches, 2 leaves, 200 transition frames, 0 interruptions, 1 cover released by its time limit, and 5 gaps of 21–25 ms against the 20 ms gate. The display captures (one every ~330 ms) show no black or foreign frame, but they are too slow to show the zoom itself, so visual continuity and cadence stay unaccepted.

Rollback copies: `/tmp/cs/18172b987bff/app-snapshot/backup/lumatv-compositor-d54bef87`, `lumatv-ui-756b3c18`. Receipts: `/tmp/cs/18172b987bff/app-snapshot/cutover-receipt.json`, `/tmp/cs/18172b987bff/glass-tv/` (idle, gate, snapshot, health JSON and captures).

## App snapshot continuity, 2026-11-16 (main 0aab0209, installed; acceptance open)

Installed compositor `d54bef87d1aee47ec7f9a98768b3bb809b307276b2babcf889ada4be38219c14`. A dormant video export no longer excludes an otherwise eligible RGB app picture; an actual video hole still does. Snapshot capture, visual handoff and transition cadence remain unaccepted on the TV. The correction was installed in Active Standby; further wake tests are held because the receiver did not remain muted.

Standby recorded 0 flips over 30.10 s. The compositor settled with zero failures; the helper and gateway remained healthy. All TV leases were released.

Compositor deployment must preserve helper `cf202dd2`, camera feeder `d9194794` and decoder libraries `389d6f76`/`be345d79`, including their boot payload copies. The separate [LumaGame handoff](lumagame/HANDOFF.md) records the app baseline.

Receipt: `/tmp/cs/18172b987bff/snapshot-tv-corrected-0aab/app-snapshot/cutover-receipt.json`. The initial failed capture and frame result are recorded in [the transition findings](research/transitions-result.md).

## This TV app list over the lifecycle limit, 2026-11-15 (source only, not installed)

The feeder forwarded SAM's whole `listApps` reply and refused it at 128 KiB; it now projects each app to id, title and icon (strings copied as written, so escapes survive), leaves out apps with no id or title, and still refuses a list whose projection does not fit or is not an array of objects. The same error showed in the controller lab because any engine error set the one global notice, which the lab draws; engine errors now set it only where the engine is the subject (its sheet, or the game's hub) and always sit on the integration's card. Needs a package rebuild (feeder `lumagame-main`, ui) to reach the TV; the TV has not been touched.

## Game stats as a plugin stepper, 2026-11-15 (main ac72b6fd, installed 21:12 EST)

Installed ui `bb48fe5301aec7fbd482155f4c040293497d2969844f5abacb555923f013528f` (replaces 3ad0204a); compositor `f9a1aca0` and sm `65f6ca69` unchanged. Helper `5a1e5d9acde86b039c08a0a5db9761fbeb5bce1639159501e862bd81aa8e995c` from the same commit, built against LumaShow `tv-cameras` 30dc1854. Quick Settings' Game stats tile is now the Gaming plugin's own stepper tile through the generic plugin tile path. After the install: 0 flips in 30 s in standby, ssgw ours with no new crash record. The Gaming plugin stays off until the owner enables it.

The plugin had no switch in Settings. Main 16cde03e adds Settings > System > Gaming, which asks in the plugin's consent words; installed 21:30 EST as ui `756b3c18864b187a0dfc89005d368587d95c99235a515fafdab9d5a737c8e6fa` (compositor and sm unchanged). The owner switched Gaming on there and added Game stats to Quick Settings through "Add a tile" (his saved panel arrangement does not show new plugin tiles until added); he confirmed the tile shows at 21:34. Choosing Compact or Full during a stream is untested here.

## Mute mark still in standby, 2026-11-15 (main fc7f3164, installed 16:34 EST)

Installed ui `3ad0204a2548a9f9220e5af87c36d2ac34775e43a2fd5138733340295bda13c3` (468e4677) and compositor `f9a1aca0f6ded2482c42f8f907664bff86baf0658841e3d80b2475824cdcd3ae` (built at fc7f3164; it differs from e412ee99 only by 431d447f's opt-in program binaries, which the compositor does not use); sm `65f6ca69` unchanged. After the reboot of 12:58 PST the set flipped about 0.9 times a second in standby: the TV's sound read muted, so the mute mark was up and hopped every 10 s, each hop a few 128x128 frames. The mark now holds still while the screen is off; measured after the install with the mark up and the screen off, 0 flips in 30 s. ssgw answering, no new crash record. The TV's mute came over CEC: `/var/log/cecmessages` has `RX507AB1` (the Denon's Report Audio Status, mute bit set) at 15:58:46 UTC, the receiver muted at a test wake; the MUOFF and standby after it sent no new status, so `com.webos.service.audio` keeps `muteStatus` true with `soundOutput` `external_arc` until the receiver next reports. Left as is.

## LumaGame second TV run, 2026-11-15 (main 04a4c1ab, installed 12:26 EST)

Installed helper `43e74d46420129ebab7293d5f722231e813fab84e3f37a1262a6976d66ad77ec` (main 9d7f7e9d, replaces 43a0d2a5; ssgw status ours, gateway true, no new crash record) and LumaGame build-id `11b01edb054731d5` (ipk `b07b60d72de82dee171e47d9f487cf52a686ca3793e907c32e1cff150e533925`, main 04a4c1ab). Rollback copies of the previous app and helper are in `/data/home/tmp/lumagame-round2-20261115/backup/`; screenshots in `/tmp/cs/3dc58534e64e/tvround2/`. The Gaming plugin stayed off.

A first launch on an empty data base made `data` 0755 and `org.nphil.lumagame` 0700. Shaders: 49 programs linked in 1537 ms on the first launch, 49 loaded from kept binaries in 16 ms on the second; the window mapped 1975 ms and 397 ms after launch. GeForce NOW (still signed in) streamed 2160p120 H265, SDR for this game, at about 88 received frames a second with no gaps. `gfn-pad`'s `EVIOCGRAB` passed a pointer, which the kernel reads as a grab whatever it points to, so LumaGame's menu never released the controller and the stream engine's grab was refused (`event9: grab refused`, EBUSY); after 2b263a35 the stream engine took the pad with no refusal and the menu took it back when the session ended. `event2` (Magic Remote) had only surface-manager and the compositor as holders and was not grabbed, in the menu or while streaming; keys written to it were delivered. Untested: controller input reaching a game (no controller presses in this window).

Open: Pair a PC on Punktfunk with no hosts stored leaves the engine's "Choose a host to link." as the page notice and inside the address sheet while the no-PC search runs. LumaTV's own GeForce NOW app shares `gfn-pad` and was not reinstalled, so it has the grab fix only from its next install.

## Nothing drawn in standby, 2026-11-14 (main 8e97b8bf, installed 19:39 EST)

Installed compositor `e412ee993c7c46f202562a2a6f414af0ff6344fa981fa5d4ffc2d3f106c35036` (6fb56b05) and ui `65963247871a8345b63e43f3390642edeeafa390a0d5a75cf56745186775cce7` (8e97b8bf); sm `65f6ca69` unchanged. In Active Standby the panel flipped 10 times a second (`fb_flip_cnt`, 10.1/s over 6 h of uptime): Home's Silk wallpaper stepped at its 10 fps and every step was a full 1920x1080 frame, the compositor at 7.2 % of a core, the GPU at 10 % (Beszel, three days). A compositor started in standby also took the screen for on, since tvpower sends it no PreparePowerOff and reports standby as `ACTIVE`/`always ready`. Measured on the set after the install, each started in standby: 0 flips in 30 s (was 300); the compositor 1.2 passes a second and 1.7 % of a core; the whole set 7.2 % busy over 60 s, from 15.6 %. With the wake's profile picker left up in standby: 0 flips, 0.3 UI commits a second (was 2-3). A wake drew Home and the picker (118 flips in 10 s, screenshot `standby-fix-wake.png`) and the next standby drew nothing. Set left in Active Standby, receiver as found, lease released. Receipts: `/data/home/tmp/lumatv-valueelide-20261112/` (`standbymeasure.py`, `wakecheck.py`, `idle.sh`).

## Reboots with the Rust gateway on; LG's extras now leave the JavaScript host, 2026-11-14 (main cb5824f5, installed 12:35 EST)

Installed helper `43a0d2a5e0124471bff8f7ee88d11277cc2dd1f26bc8e1345838f3aa895b0938` (built from 092813e1, with the Beszel restart fix 8bc6e807) and `tools/declutter.sh` `faeaa0f6`; the gateway binaries are unchanged. Five reboots through the Homebrew Channel service: each time the plugin came back by itself, `ssg_https` bound to `ssgw-accept`, the gateway answering about 24 s after the kernel started with the stored client, no crash record, VmRSS 1.2 MB.

The boot check for LG's extras had never worked on the set: the boot hook's PATH has no `/usr/sbin`, so `ls-monitor` was not found and the six services stayed loaded in the JavaScript host (37.9 MB resident) on every boot. It now calls `/usr/sbin/ls-monitor`, checks again after the last pass (the activity manager restored most activities after the first pass on two boots and the services loaded at 40 s), and records when it finds none. On the last boot the first check found five of the six, restarted the host once, and the host was not running at 185 s. Set left in Active Standby, receiver as found, lease released.

## Rust gateway for Home Assistant live, 2026-11-14 (main 421c10f6, installed 11:57 EST)

Installed helper `b8d029ff339d607ba6cb61d53583371b469a2ecf0c50a26fca99e9e812bde9ce`, payload and staged `ssgw/ssgw` `d8a3748e249bfe98f56910550da6d79e88dec7cf514e48be441d2164cc960b87` and `ssgw/ssgw-accept` `0e186a7c`, `tools/lumatv` `877c827d`, `tools/ssgw.sh` `2e495bec`, `tools/autostart.sh` `6dd9e7d3`, `tools/declutter.sh` `e11af28a`, and by cutover ui `c250ed9f` (the plugin's page; compositor `41c82deb`, sm `65f6ca69` unchanged). The `ssgw` plugin was switched on: `/etc/xinetd.d/ssg_https` is bound to `ssgw-accept`, the gateway runs as root (luna-send does not answer the plugin's user) and holds 0.8 MB resident.

Checked on the set with Home Assistant (`media_player.living_room_tv`): the first connection after switching on registered through LG's gateway and the next one was served by the gateway with the stored client; connect state (system info, apps, inputs, channels, volume, power, sound output, foreground app) and live app changes reached Home Assistant; mute and unmute, volume up and down, RIGHT and LEFT through the pointer socket, a notification (drawn as LumaTV's toast), launching YouTube and power off all worked through it. Crash checks: SIGABRT recorded and restarted in 2 s, Home Assistant back on the gateway 8 s later; SIGSTOP killed after 30 s of missed health checks and restarted in 3 s, Home Assistant's reconnects meanwhile served by LG's gateway (a notification through it shown); a third crash within 10 min gave up with LG serving; Try again started it again. Records are in `/var/lib/lumatv/ssgw/crash/`. A SIGSEGV sent with `kill` is absorbed by Rust's stack-overflow handler and is no crash test. The crash and give-up notifications reached the owner's phone through Home Assistant (confirmed by Nitin). Not yet run: a reboot with the plugin on, the boot restart of the JS host for the extras, standby/wake over hours, the seven-day soak. Set left in Active Standby, receiver as found. Receipts: `/data/home/tmp/lumatv-valueelide-20261112/` (`session.log`, `ssgw_tv.py`, `crashcheck.sh`, `ssgw-toast.png`, `ssgw-fallback-toast.png`).

## Netflix menu response, LumaTV's compositor against LG's, 2026-11-14

Measured on the panel with the display driver's own flip counter (`/proc/lg/fbdev/fb0/status` `fb_flip_cnt`), so both compositors are read the same way: 24 key presses on Netflix's browse page under each, the screen still before 5 of them. From a still screen the first change came 202-217 ms after the key under LumaTV's compositor and 204-230 ms under LG's, so the delay is Netflix's own and the compositor adds nothing measurable; the longest gap between flips during the move was 18-36 ms against 20-41 ms. The other 19 presses landed on a moving screen: Netflix plays a preview with subtitles in the focused tile. Direct scan-out would not shorten this. Tools: `/data/home/tmp/lumatv-valueelide-20261112/` (`nflat.py` on the set, `netflix_lat.py`, `netflix-lat.jsonl`, `nf-lumatv.png`, `nf-lg.png`); set left in Active Standby, receiver as found.

## Six LG extras off, measured, 2026-11-13 (main 28c49074, installed 23:09 EST)

Installed `tools/lumatv` `e849033d`, `tools/declutter.sh` `d8511b17`, `payload/declutter/dc.py` `00bf2f7a`, `groups.txt` `d77d41ef`, `items.txt` `f2a7548f`, then `lumatv lgextras off`: the 13 activities of homeconnect, billing, igallery.preview, universalqcard, sportsalert and magicnum are cancelled, persist is on, and after a reboot (through `org.webosbrew.hbchannel.service/reboot`; `/sbin/reboot`, a link to systemctl, did nothing on this set) none came back, with the sysbus repair and the compositor up (failures 0). LG had loaded five of them into the JS host at 17 s, before the boot pass cancelled them at 39 s, so the host stayed resident at 37 MB until one `lumatv sysbus restart`; after it the host did not start in 2.5 h with Home Assistant disabled. With Home Assistant enabled again it starts about 50 times an hour in standby (17 MB PSS, 93 % resident, about 2.8 % of a core). Findings and verdict: `docs/research/ss-gateway-rust-plan.md` (Step 1 result). Not yet built: the host restart after the boot cancel. Home Assistant's `webostv` entry was disabled 20:09-00:40 PST for the measurement and is enabled and loaded again.

## LG unified service repair kept across installs, 2026-11-13 (main 9be8ed51, installed 21:47 EST)

Since the Nov 11 22:12 install the repair had been off: every `cutover.sh disable` reached `lumatv stock-ui-restore` through `recover-home.sh`'s stock path and that turned the repair off, so `ss.gateway` ran LG's module again at 22% of a core (60 s, Active Standby). Now only the owner's escape and `cutover.sh revert` release it; an install's disable and a supervisor fallback keep it. Installed `tools/lumatv` `8bb753a501b93992ae9bdc7f87844157fc9951b24fe0db114ccff8cafff9fabb` and, through a cutover from the rebuilt bundle (compositor `41c82deb`, ui `3352a729`, sm `65f6ca69` unchanged), `recover-home.sh` `9d267985d0867e2121207798a8df4bd9b0caadcf4f90c60ac9e68872b0bd1cb0`. After `lumatv sysbus on` a full disable/install/probe/enable left `enabled:true, launcher:ours, moduleOk:true, loaded:patched` with no new `sysbus: off` line. Over 60 s in Active Standby the repaired host used 27 ticks (0.45% of a core) across two short-lived processes: Home Assistant reconnects about every 10 s while the set is in standby, each attempt starts the host, and it exits when idle.

Known: `sysbus.sh off` cannot unmount the wrapper while the server's shell holds it open ("the wrapper could not be unmounted"), so `off` leaves the bind in place. The compositor bundle's libraries now come from `~/.cache/lumatv/m64/lib` (copied from the set and checked against its `bundle.manifest`). Receipts: `/data/home/tmp/lumatv-valueelide-20261112/` (`session.log`, `sysbus_pass2.py`).

## Rust Beszel agent live, 2026-11-13 (main b5082c23, installed 21:06 EST)

Installed in Active Standby: helper `b7ef6606197ec08ccdadcaf44fefdb0289ea80e60ef46c21e5317c9402d874e2` (replaced `47e55c08`, from bcdc48d0), `tools/lumatv` `b27105c252c46911ae3f48d27701ed127ee80fbac8ef9915c77790db4cdecc15` (replaced `65369adc`), payload and staged `beszel/beszel-native` `8459234088e8eb158a5f203ce91970844d0b7998bb719e75575cbd6cc32a5fde`; `beszel-agent` 0.21.1 `eb4e7ac9` stays beside it as the fallback. The helper runs `beszel-native`; it connected to the hub (0.21.2, Unraid `henrygd/beszel:latest`) and the hub's records for "LG TV" carry the same fields as before plus eMMC read/write rates. Over 180 s in Active Standby: 0.01 s CPU (0.006% of a core) and 1.1 MB resident, against 0.05 s (0.03%) and 11.9 MB for Beszel's agent measured just before. The first native build (bcdc48d0) answered the hub's monitor sync on connect with an error; b5082c23 fixed that and the TV runs it.

Not tested on the TV: the fallback to Beszel's agent (host test only), start after a reboot, Wi-Fi signal (the TV is wired). Receipts: `/data/home/tmp/lumatv-valueelide-20261112/` (`session.log`, `measure.jsonl`, `backup/`).

## Long row values elided, 2026-11-12 (main cc36e1b9, installed 00:44 EST)

A value row's text now takes at most half the room beside its tile and ends in an ellipsis, so the Beszel hub key no longer runs over its label. ui `3352a7292f30efc330bcf17b65324017efa8e960ccc54ff3c7f9e46d77b76d11` by cutover (replaced `f84d0227`); compositor `41c82deb` and sm `65f6ca69` unchanged. Failures 0. Settings › System › Beszel checked on the set; set left in Active Standby with the receiver off. Receipts and the rollback copy: `/data/home/tmp/lumatv-valueelide-20261112/` (`session.log`, `settings-beszel.png`, `backup/`).

## Beszel plugin live, 2026-11-11 (main ab2796b2, installed 22:11 EST)

Installed in Active Standby by the standard path: helper `47e55c08403cc502b85cee32025bb3b3a64e1adb65121ba44f2510feedb7faeb` (replaced `fbca937e`), `tools/lumatv` `65369adc8bb57af4021cf8fe6e59affd3b1e0533425ff67ee9e9884a0fc10efb` (replaced `6de596c7`), payload `beszel/beszel-agent` `eb4e7ac9340d380b19ab18261301b18813c1e46ebab5f0e4bf8cb6c86b4d5c20` (0.21.1) and `beszel/nvtop` `44871d3d28259ea907d6ea7d891fa1b88ea903144884ef30ccb024dfdc5e300c`, both staged by `helper start` into `bin/beszel`; ui `f84d022773f89faceac20fff03fd7c32e27d33bd8b5f3d5aa7fe8d26f3e112fa` by cutover (replaced `694bee44`); compositor `41c82deb` and sm `65f6ca69` unchanged. Failures 0.

The hand-started test agent was stopped and its fingerprint moved to `beszel/data/fingerprint` (19999, 0600), so the hub kept the same system ("LG TV"). The plugin was switched on and given the hub's address, key and token through the helper's settings and secret routes. The agent runs as uid 19999 under the helper, about 12.6 MB resident, and kept running (same pid) through a wake and a return to Active Standby. Settings › System › Beszel shows "Connected to beszel.nateshome.net". The hub had the system up with a 03:17:35Z sample: CPU 20.6%, memory 59.1%, Apps disk 36.6%, Data 51%, soc 44 °C, Mali-G52 MC3 6.9% with 98 MB, eth0 traffic.

Not tested: start after a reboot, the agent's effect on the UI with the screen on, and an agent restart after a crash. Receipts and the rollback copies: `/data/home/tmp/lumatv-beszelinstall-20261111/` (`session.log`, `settings-beszel.png`, `backup/`).

## Faster tuner channel changes, 2026-11-11 (main 0fd2db2a, installed 19:58 EST)

Helper installed from 0fd2db2a in Active Standby (payload and `/var/lib/lumatv/bin`, `helper start`): sha256 `fbca937e11a615148a5258a35bd3ca224589aa025018eda84b976d2315693cf1`. It replaced `63fc7a59` (c49887e0, the stage logging, installed 19:26), which had replaced `2865cb90`; both are in the receipts' `backup/`.

Measured as Marquee's iOS LiveEngine asks: one client, each change a new `GET /auto/v<guide>` that takes the tuner from its last stream, alternating 2.5 (RF 32) and 5.1 (RF 27) every 8 s, the TV in Active Standby. Client times are from the request; stages are the helper's log. Means, with the range:

| Stage | Before (`63fc7a59`, 10 changes) | After (`fbca937e`, 60 changes) |
|---|---|---|
| Take (last stream let go) | 0.21 | 0.08 |
| Tune to lock | 0.55 | 0.51 |
| Tables | 0.25 (0.09-0.85) | 0.35 (0.09-0.77) |
| First packet | 0.02 | 0.00 |
| First whole picture after the tables | 0.76 (0.05-1.34) | 0.33 (0.00-0.92) |
| Station picture shown (client) | 1.86 (1.17-2.78) | 1.35 (0.87-1.87) |
| Playing: audio to the first picture's PTS + 0.30 s (client) | 3.03 (2.33-3.82) | 2.53 (1.76-3.87) |

LG's Live TV on the same channels, panel on, 12 changes from the key: sound 0.80 s (0.65-1.01), picture 1.39 s (0.87-1.69). The first picture now comes as fast; motion and sound still start 1.19 s after it on average (0.71-2.16), because LiveEngine starts both together once the audio reaches the first picture's time plus 0.30 s and these stations send a picture's audio well after the picture. Live TV starts the sound first. Closing that gap is a LiveEngine change, not a tuner one.

5.1 lost its picture once, 0.6 s after its first picture on one change: a slate stood in for 3.1 s. The kernel log showed no tuner event then. It did not happen again in 60 more changes and a 90 s hold; in the 30 changes with the demodulator read every 0.25 s, it counted no packet errors while streaming and no stream had an audio gap over 0.36 s.

Not run on the set: Live TV taking the tuner within the 1 s a released pipeline plays on; a stream preempted or failed while its pipeline is kept; the plain path (a picture that is not MPEG-2) with early routing; a channel whose PIDs changed since its last stream (routed again, unit-tested only); changes within one RF channel; changes with the panel on; the iPhone itself (the client was emulated). Left in Active Standby; receiver off and unmuted. Receipts: `/data/home/tmp/lumatv-tunerswitch-20261111/` (`d_*.jsonl`, `after_log*.txt`, `demod3.log`, `dclient.py`, `inst.py`, `backup/`).

## Native Home stub live, 2026-11-11 (main 332ecd7d, installed 12:57 EST)

Installed from 332ecd7d in Active Standby through `compositor/tools/build-tv.sh`, a copy of the bundle to `/tmp/lumatv` and cutover `disable`, `install`, `probe`, `enable`. `disable` exited 1 with "could not restore stock UI; Home recovery failed": in standby the display capture has no bytes, so Home could not be verified visually; LG's compositor and Flutter Home were up, and `install`, `probe` and `enable` then passed (live, mounted, enabled, failures 0). Installed sha256: compositor `41c82deb13097748b1699416428749ebbd7cd1ff326156d23eabc3e9a16812c2`, ui `694bee44afcd95425aba5138311612b69cb100fd2d319ea8eb192e95873d39a6`, sm `65f6ca69` (unchanged). Replaced: compositor `eeb157e7`, ui `8aaa4114` (backups in the receipts). Helper and `tools/lumatv` unchanged.

- HDMI 2 by launch: only LumaTV's input pill on screen at 1.4 and 3.4 s; `mask` app `com.webos.app.hdmi2`, rect 0,556 1506x168, no keys, active then inactive by 8 s. The switch by the remote's input picker was not run.
- Live TV CH+: only LumaTV's channel banner; Live TV's claim unchanged (two rects, keys 402 and 403, holdMs 6500). CH- put the channel back.
- `tools/homestub-native-tv.sh` with saver and wake: 18 PASS, 1 FAIL in 58 s. `launch-over-app`, `restart`, `saver`, `saver-end`, `wake` (standby, wake to Home, stub restarted with `boot:true`) PASS. `foreground` FAILED at the swap: HDMI 2 was running in the background from the HDMI check and took the front when the web stub left; with no input running the swap lands on Home.
- HDMI 2 in the background, the Home key, then a SAM launch of Home, three rounds: Home in front at 2 and 6 s each time; no stale-event line in the journal.
- `lumatv homestub-kind native` after closing HDMI 2: mounted and SAM native, boot direct kind native, one `lumatv-homestub` (VmRSS 4 kB), Home drawn normally.

Left in Active Standby with the native stub in place and boot direct on; receiver off and unmuted. `lumatv homestub-kind web` puts the web stub back. Not yet seen on the set: a cold boot or reboot with the native stub. Receipts: `/data/home/tmp/lumatv-homestub-20261111/` (`checks/`, `inst.py`, `installed.json`, `backup/`).

## Native Home stub on the set, 2026-11-11 (main 6414c3ed)

`tools/homestub-native-tv.sh` (stub `1a9e47e2`, compositor as installed): `launch-over-app` PASS. SAM ends and restarts the unregistered stub for a launch of Home, and skips that for a stub under about 3 s old (`skip_by_launching_time`, measured at 2.1, 2.7, 3.1, 3.6, 4, 6, 8 and 10 s); the earlier failure was the probe's own restart 2.7 s before, and the probe now waits that out. A later run failed `restart` and `app-again` on a race: SAM's launch event for the restarted stub arrived after the probe's launch of HDMI 2 and the compositor raised Home over it. The compositor now leaves such an event alone when the stub's card is under 2 s old and under an app (`home_life_event`); not run on the set. Saver and wake were not run. The web stub is back on the set. Receipts: `/data/home/tmp/lumatv-homestub-20261111/`.

## LG unified service CPU repair, 2026-11-10 (main 88cf849e)

The private `webos-sysbus.node` repair is installed and enabled for the unified JavaScript service host only; the global LG module is unchanged. Installed repaired module SHA-256: `e8b2a6719af992df973ab243da11e4a0d49e6dd861e9a61677cacb45ac750717`. Original tools are backed up at `/var/lib/lumatv/backups/sysbus-88cf849e`. `lumatv sysbus off --restart` restores the stock launcher and running module. After the 2026-11-11 05:38 reboot, `lumatv sysbus status` reported the boot hook ran and the host (`ss.gateway`, 9 services: jsserver, igallery.preview, homeconnect, secondscreen gateway and client, universalqcard, billing, sportsalert, magicnum) loaded the repaired module with no restart needed. None of those services is in the video path.

Three 30-second screensaver samples with Home Assistant connected measured 0.0666%, 0.0666% and 0.0666% of one core, versus 21.446%, 21.245% and 21.380% before repair. All repaired samples retained the same process and active, owned screensaver. Home Assistant mute and restore reached the native audio service; volume 57 and ARC output were preserved. The conditional Rust replacement is unnecessary at this measured load.

Receipts: `/tmp/cs/18172b987bff/` (`sysbus-install-receipt.json`, `apiadapter-before-3x30.json`, `apiadapter-after-3x30.json`, `sysbus-ha-muted.json`, `sysbus-ha-restored.json`). For a broken client the repaired loop reads the error once and stops polling it; LG's bus library still closes that connection only after the JavaScript garbage collector frees the request objects, so the descriptor can outlive the request. One closed after 1.1 s; two others outlived a 3-s window and were gone within 5 min in the same process. The stock module has the same release path. Release latency beyond these three cases is unmeasured.

## LG Channels control, 2026-11-10 (main 6cabee76)

Installed UI `8aaa411479f226ccedd767c8379e826c3d37e358862f3c89142b6e15e6d6b827` and helper `2865cb902fd08034b6097e4ab563b0e45c2f87508478a1bc06fc63e2bc3b7500`. The TV UI switched LG Channels off and on; off reported no running LG Channels process and persisted through a helper stop and start. The prior native close trial removed a running LG Channels process. Antenna Live TV displayed moving broadcast pictures. Network tuner 2.1 returned 1280×720 MPEG-2 video and AC-3 audio; the lineup and XMLTV guide responded. Reboot and early-boot behavior remain untested.

Left on Home with LG Channels enabled, receiver on and unmuted at -30 dB. Receipt: `/data/home/tmp/lumatv-lgchannels-20261110/`.

## Bounded remote logging

`base.logging` owns `enabled` (false), `host` (empty), and `port` (514). The About > Logging page edits those schema-backed values. Addresses are bare IPs or DNS names, not URLs or host:port pairs. Invalid updates leave the stored configuration unchanged. `GET /v1/logging` uses the standard topic envelope; `active` means the UDP worker is configured, never that a collector received a packet.

`GET /v1/logging` reports remote-forwarding status, not application capture consent. `base.logging.enabled` gates UDP output only; bounded local collection is independent. No supported external-app capture or opt-in API exists. Optional application capture requires its own explicit consent; Stats or overlay visibility is unrelated.

Ordinary producers send nonblocking Unix datagrams to `/tmp/lumatv-log.sock`: one `<PRI>tag: message` record, at most 4096 bytes. The helper owns `/tmp/lumatv-logs/current.log` and `previous.log`, each at most 512 KiB including newlines. The aggregate retained ordinary log payload is at most 1 MiB. The collector refuses non-RAM filesystems, oversized existing files, symlink files, and a second owner; there is no flash fallback. Producers drop records rather than block when unavailable or full. Socket buffers, record buffers, native readers and bounded Details tails are separately fixed overhead, not part of the retained-payload limit. Legacy user log files are not deleted or maintained as aliases.
The two logging workers reserve 128 KiB stacks each. Every helper-owned Unix and UDP logging socket requests 8 KiB send and receive buffers (Linux doubles these values for bookkeeping); no application-side record queue grows with collector downtime.
The collector accepts only a private directory owned by its effective uid, and descriptor-verified RAM regular files with mode0600, one hard link, and a collector ownership header. Directory-relative opens/rotation are pinned to the verified directory descriptor. Each retained file starts with LUMATV-LOG-V1 and a newline, counted inside512KiB and ignored by exact-tag readers; unrelated existing files are refused without adoption or truncation. The private128-byte owner.lock also records the bound socket identity. Startup removes only a matching, inactive stale collector socket; an unrelated or active socket is preserved. The socket parent must be trusted private/sticky RAM storage, and shutdown leaves any inode/type/owner replacement untouched.



The passive native source tails only LG’s existing RAM-backed `/var/log/messages`, starting at the end and handling truncation and replacement. It does not replay compressed rotations or override LG’s filtering. Critical kernel records (severity 0–4) use an independent, nonblocking `/dev/kmsg` descriptor positioned at the end; `/proc/kmsg` and the global kernel log cursor are never consumed. Native source availability, errors, gaps and dropped submissions appear under `value.sources`; unavailable sources are not claimed as covered. Kernel records can also appear in LG’s stdlog, so duplicates are possible. Neither LG daemon nor its whitelist/configuration is replaced or reloaded.
The independent critical-kernel source is outside LG’s accepted stdlog filter; its only selection is severity 0–4. It leaves LG’s readers and policy untouched rather than claiming LG approved those additional records.


The 1 MiB limit does not cover LG’s pre-existing native logs, the separately retained 768 KiB compositor trace, or the existing eight bounded crash diagnostic archives. Crash Details continues reading failure snapshots, not the current log window. These intentional diagnostics are not ordinary logger fallback storage.

The gated installer must stage the helper, matching `tools/lumatv`, and matching producer components together. The canonical apply, boot and `helper start` paths remove only obsolete `helper.json` `log.maxBytes` atomically before helper execution, preserving `log.level`, every other configuration byte, permissions and ownership. All product `helper.json` writers take an exclusive flock on the stable containing data-directory inode before opening/replacing the file; currently the canonical migration is the only production writer, while the helper itself only reads this process configuration and keeps runtime settings elsewhere. Invalid JSON or a detected external content/metadata change aborts migration without replacing the file. This serializes cooperating product writers; it does not claim compare-and-swap protection against an arbitrary external root editor in the final check/replace window. A helper-only binary replacement bypasses this mandatory migration. The product never ships a home collector address as a default. An owner-specific initial enabled/address/port change is a separate gated action. No native service configuration, firewall, port, DNS or collector changes are required.

The Netflix-button gate decodes `app:<id>` and `nothing` choices and checks mapped/foreground results, not journal phrasing. Other configured action types are reported as unsupported without invoking the button.

## Home Assistant weather sun times and UV, 2026-11-10 (main 82f1a3cc, installed 17:08 EST)

Helper `eead0c88` replaced `7dce7f81` in the package and state directory; ui `9933fdd9` replaced `0f24fb79`. Compositor `eeb157e7`, sm `65f6ca69`, `tools/lumatv` `0473b152` and `helper.json` are unchanged. The helper and UI restarted without a reboot.

Accepted on the TV with Pirate Weather still selected: today's sunrise 07:05 and sunset 17:38, overview UV PEAK 5 Moderate, Details UV TODAY 5 with Peak · Moderate, and a separate Cloud cover 0% row below the humidity gauge (34%). Light and dark at normal and 200% text, current UV 0 taking precedence over a daily peak, and missing UV without a marker were checked on the host only. Other TVs and other Home Assistant weather providers are untested.

Receipts: `/tmp/cs/18172b987bff/weather-tv/` (`installed.json`, `weather-details-state.json`, `acceptance.json`, `as-left.json`, `session.log`; rollback binaries in `backup/`). Left Active on weather Details, receiver settings untouched, lease released.

## Exact half-step volume to phones, 2026-11-09 (main f5afe326, installed 20:27 EST)

The phone remote's state now carries the receiver's `level` and `max` unrounded (41.5, 72.5), for LumaRemoteKit 1.0.3 / Marquee 0.1.29, which the one paired iPhone runs (`devices.json` app "Marquee 0.1.29"). Helper-only install with the TV in Active Standby: `lumatv-helper` 7dce7f81 replaced 658d0a76; ui 0f24fb79, compositor eeb157e7, sm 65f6ca69 and `tools/lumatv` 0473b152 unchanged. The plugin is on and listening on 18733. Not tested: the phone showing a half step against the receiver (receiver in standby at install).

## Saver after Home's dim: camera pop-ups no longer restart LG's timer, 2026-11-09 (main c86426e9, installed 20:11 EST)

LG's screen manager restarts its ScreenSaver timer every 30 s (`startScreenSaverResetTimer`) while `getForegroundVideoWindow` lists a `fullScreen` video. The compositor listed each camera pop-up's element at the feeder's whole-screen rectangle, so every pop-up counted as a full-screen video: LG's dbg-log of the 18:36 idle run has 8 `removeNopTimerHandler ... ScreenSaver:180(option:reset)` by `screenmanager` between 18:36:26 and 18:41:57 EST, each after a `full screen playing` verdict for `org.nphil.lumatv.cameras` at a `vwin: claim camera-popup granted` (1348,145 520x292). That confirms the [INFERENCE] in the idle timers entry below; the panel dim's 61 backlight writes in that run were followed by no restart. Each element is now listed where its claim placed it, `fullScreen` only when it covers the output. Home's dim level moved only at the 30 s beats (first step at 3:33, floor at 5:12) and now follows the stillness at every step. The weather view's UV gauge has no knob when the UV index is unknown.

Standard cutover with the TV Active on Home, a toast first: ui `0f24fb79` (replaced `a4d0a797`), compositor `eeb157e7` (replaced `fba0b770`); sm `65f6ca69`, helper `658d0a76`, `tools/lumatv` `0473b152` and `helper.json` unchanged.

- Idle, accepted, one run, Home left alone after one key at 20:11:50, sampled every 2.5 s: the dim began at 3:00 (want 0.99 at 3:05, then 0.01 every 8 s) and reached 0.85 at 4:58; LG's timer counted down from 298 s without a restart and the saver was up at 5:01 (4:58 the sample before). LG's dbg-log over the run has no ScreenSaver restart and no `full screen playing`. One key took the saver down and Home back to full within 3 s.
- Weather Details with the feed's UV index null: a dash and the bare scale, no knob (`checks/uv-details.png`).

Not tested: a camera pop-up during the idle wait on the set (no camera event arrived in the run; the vwin test covers the listing), other dim and saver waits. Left: Active Standby by the power key, receiver off and unmuted at -19.5 dB, `helper.json` as found, lease released. Receipts, not in git: `/data/home/tmp/lumatv-saverdim-20261109/` (`session.log`, `as-found.json`, `found2.json`, `rel/installed-c86426e9.json`, `rel/backup/`, `checks/idle7.json`, `checks/idle7-logs.txt`, `checks/idle7-saver.png`, `checks/uv.json`, `as-left.json`, `tvlogs/` with the 18:36 run's dbg-log).

## Backyard on TCP in Rebroadcast, 2026-11-09 (Scrypted setting only; nothing installed on the TV)

Backyard (camera 88) went grey on Home for 2 to 6 s after a return from an app because Rebroadcast read its two streams with `FFmpeg (UDP)` and lost the key picture. Its RTSP parser (`prebuffer:rtspParser-channel0` for Stream 1, `-channel1` for Stream 2) is now `Scrypted (TCP)`, as on the other cameras, set at 18:56 through the Scrypted client (`putSetting`). To revert, put both back to `FFmpeg (UDP)`; the settings before are in `backyard-prebuffer-before.json`.

- Tile, five rounds each (20 s in Marquee or YouTube, alternating, then Home; the helper's picture for the tile, 429x209, asked every 0.5 s for 15 s; flat = sd under 4, matched by panel captures): before 4 of 5 rounds grey, 0 / 6.7 / 2.0 / 6.3 / 2.7 s (17.6 s in all, longest span 6.7 s); after 0 of 5, 0 s. The first answer for the tile still takes 1 to 2 s in some rounds (before 2 of 5, after 3 of 5), which is the feeder's start and not the parser.
- Pop-up and full view after: Backyard pop-up picture at 0.08 s, live at 0.56 s; Back Door 0.17 and 0.48 s; Backyard full view live at 1920x1080 h265 (capture 19:02:39).
- NAS, 30 s windows with the TV on Home: the scrypted container used 1.53 and 2.27 cores before, 1.23, 2.09 and 2.23 after, which varies with the NVR and detection more than with this change. The Rebroadcast process (`@scrypted/prebuffer-mixin`) used 0.24 to 0.25 cores after against 0.247 over its whole 5.7 days; Backyard's two ffmpeg used 0.01 before. Camera traffic is 2.2 Mbit/s over TCP after (`ss` bytes received); the same streams are declared 2.25 Mbit/s before (a per-flow count of UDP is not available, conntrack accounting is off).

Not tested: a camera or Scrypted restart with the TCP session, a run longer than five returns, Stream 1 or 2 alone. Receipts, not in git: `/data/home/tmp/lumatv-backyardtcp-20261109/` (`before.json`, `after.json`, `before-r*`, `after-r*`, `pop-after.json`, `full-open.png`, `nas-*.txt`, `as-left.json`). TV left as found: Active Standby, receiver off and unmuted, `helper.json` as found, lease released.

## Idle timers, status bar, perf, Apple TV and feeder install, 2026-11-09 (main 872f9363, installed 17:53 EST, rebooted 18:04)

Standard cutover from Active Standby: app package files (`items.txt` f6685b2a, `theme.json` 28cb6c8a, `layout.json` ebdc79e3), ui `a4d0a797` (replaced `0e7230c6`), compositor `fba0b770` (replaced `6cded4b2`), then helper `658d0a76` (replaced `30f067a6`); sm `65f6ca69` and `tools/lumatv` `0473b152` unchanged. The builds carry cbaa4dbc (idle timers), 346f367d and 4b1e9885 (perf), 3f6e3759 (status bar; Nitin approved the Full width designs 9 Nov 17:40), 7eb35094 (feeder kept 30 min), d57e1a46 (Apple MFi kept) and the test and clippy fixes 44dad141 and 872f9363. Rebooted from Active Standby at 18:04 so the `mfi` bind goes.

- Wake, before and after the reboot, accepted: Active in 3.9 and 3.8 s, the first RIGHT moved the focus, Quick Settings full, no `at most` or `scene is full`. The log's `room` is what is left of 512/256/64. Used: Home 122 layers, 44 groups, 12 tracks; Quick Settings open 170/68/13, the same over five opens and closes; Settings 171/35/15, back to Home's numbers after. The 13:11 peak was 176/68/13.
- Apple TV after the reboot, accepted: `/usr/sbin/mfi` not mounted, window 1.3 s after start, in front at 2.3 s, on the profile picker.
- Gate at 120 Hz, 3 cycles, dropped / bursts over 20 ms: home-widgets, quick, switcher and keyboard pass at 0/0; apps-grid 2/2, settings-scroll 1/0 and home-dpad 1/0 fail, home-dpad also on one first frame of 478 ms (the others 6 and 20 ms). The afternoon's tvc6 run passed 2 of 7 (home-dpad first frame 346 ms; 195 ms after the focus-dim removal).
- Idle, accepted: `homeDim` 180 s over 120 s, LG's ScreenSaver timer 300 s, both Settings pickers offer 1, 3, 5, 10, 15, 30 min, 1 h, 3 h and Off, LG's values unchanged. Home left alone dimmed in four steps to 0.85, starting between 3:23 and 3:39 and done by 5:13, and one key brought it back. The saver did not come in 8 min: LG's timer restarted seven times, each when the panel dim let go, while the Plant Room Cat Feeder camera popped up for a cat [INFERENCE: the pop-ups restart it].
- Status bar Full width and the ticker switch in the layout editor, accepted; there were no unread notifications. Sound shows the receiver. Weather shows dashes for UV and sunrise and its labels fit; the UV gauge's knob still sits at 0 under the dash.
- Cameras: Front Door pop-up live in 898 ms on a new feeder, Back Door in 485 ms; OK held on a pop-up opens its snooze menu; Office full view main h265 3840x2160, live in 168 ms. Backyard after 20 s in Marquee had a picture at 1.1 s, then was flat grey from 5.1 to 8.6 s (the lost key picture above).

Left as found: Active Standby, receiver off and unmuted at -22.5 dB, `helper.json` as found (a test event answers 403), lease released. Not tested: the status bar's glyphs and ticker with unread notifications, the saver after 5 min of idle without pop-ups. Receipts and the rollback copies: `/data/home/tmp/lumatv-integrate-20261109/` (`session.log`, `rel/installed-872f9363.json`, `rel/helper-installed.json`, `pkg-installed.json`, `reboot.json`, `w1.json`, `w2.json`, `appletv.json`, `gate/`, `qs-cycles.json`, `checks/`, `pop-int.json`, `okhold.json`, `rel/backup/`).

## Camera fixes: Office 4K, door pop-ups, Backyard tile, 2026-11-09 (ScryptedBridge 0.2.7 deployed 17:13 EST; helper default only, no TV install)

Office full view came up h264 896x512, not 4K: Rebroadcast's default prebuffer session for the camera ran on the first stream it listed, because its start-up call for the stream options (the Reolink plugin, 5 s timeout) had failed. The bridge's address was right; the stream behind it was not. Re-saving the camera's Rebroadcast default stream (`prebuffer:defaultStream`, camera 128) restarted the session as main h265 3840x2160 at 25 fps, seen on the TV at 16:37 (`/data/home/tmp/lumatv-camfix-20261109/item1/office-full.png`). If a camera comes up small again, compare its streams' `prebuffer:detectedCodec` and `prebuffer:detectedResolution` in Rebroadcast's settings with the declared sizes and re-save the default stream. The bridge does not detect it.

Door pop-ups took 705 ms (Front) and 784 ms (Back Door) against 427 ms warm. Two parts vary: the bridge's answer and the feeder's start. The answer is 5 ms warm but took over 100 ms in 27% of 924 live starts between 2 and 9 Nov (up to 926 ms): once its 60 s copies had expired the bridge read the camera's stream description (Reolink, 150-185 ms) and its Rebroadcast settings (150 ms) one after the other. A first picture came 150-200 ms after the start on a kept feeder and 330-520 ms on a new one (median by idle gap: under 30 s 161 ms, 30-120 s 204, 120-600 s 332, 600-1800 s 416). Bridge 0.2.7 answers from the last read however old and reads again behind the call, reads both at start and when the ticked cameras change, and reads the two together for a camera never read. The helper's `cameras.feederIdleSeconds` default is now 1800 (was 120): a parked feeder holds no pipeline and 18.0 MB (VmRSS, MemAvailable 830 MB of 2.0 GB). On the set with `feederIdleSeconds` 1800 in `helper.json`: Back Door 150 s after the last stream, the same feeder pid kept, the bridge answered in 5 ms, first picture 154 ms, live video 431 ms (784 before). Front Door on a new feeder right after a helper restart: bridge 5 ms, first picture 573 ms, video 849 ms. The installed helper (30f067a6) still has 120 s until the next helper install.

Backyard's tile went grey after a return from an app. The bridge's stills ffmpeg ran with `-fflags nobuffer`, which discards what is read while probing, and the first of that is the key picture Rebroadcast replays at once: every start decoded P pictures with nothing to refer to and made 16 flat-grey pictures (3.2 s at 5 a second) on Stream 1 and 9 on Stream 2, in 3 of 3 runs each; without the flag 0 in 6 of 6 and 3 of 3, first picture 0.2-0.8 s. The flag is gone, and a camera whose streams carry no sizes (H.265: Rebroadcast cannot read them) feeds from its low-resolution stream (Backyard Stream 2, 768x432, not Stream 1, 1920x1080 with 634 KB key pictures). On the set after 20 s in Marquee and back: the tile had a picture 1.1 s after the Home launch (before: flat grey for the first 2.7 s and at 3 of 10 later samples up to 89 s), and one 0.85 s flat span at 3.5 s. What remains is a damaged key picture: Rebroadcast reads this camera over UDP, and a lost packet leaves grey until the next key picture. Switching Backyard's Rebroadcast parser to TCP (a Scrypted setting) is the untried fix.

Not tested: a gap over 30 min (the feeder ends and the next pop-up starts a new one), other apps' video while a feeder is parked (a session ends with its pipeline unloaded), the first pop-up of a battery camera, the 1800 s default as an installed build, Backyard over a longer run. Left as found: Active Standby, receiver off and unmuted, `helper.json` as found (a test event answers 403), lease released. Receipts: `/data/home/tmp/lumatv-camfix-20261109/final/` (`pop.json`, `feeder.txt`, `grey.json`, `backup/helper.json.as-found`), `item3b/`.

## Home focus dim removed, 2026-11-09 (main 7b442d73, installed 16:54 EST)

Home no longer dims the other cards and the dock when the focus enters the cards (measured on the set: cards 0 to 2 %, dock 12 %). The selected card keeps its lift and highlight; the dock's glass still lights while the focus is on it. The idle panel dim is untouched.

Standard cutover from standby: ui `0e7230c6` (replaced `55c1832c`); compositor `6cded4b2`, sm `65f6ca69` and helper `30f067a6` unchanged. The ui build also carries the other ui commits that reached main since `55c1832c` (camera pop-up OK, weather view, Sound route). Left as found: Active Standby, receiver off and unmuted.

Frame gate at 120 Hz, 3 cycles each, old build then new: Home widgets 3 dropped / 1 burst over 20 ms, then 1 / 0; most layers in a frame 107, then 84; Home d-pad 0 / 0 on both, layers 93, then 76, first frame 242 ms, then 195 (both fail the 50 ms bar). One run each, so the drop counts sit inside the earlier run-to-run spread (0 to 2). Screenshot with focus on the Smart home card, nothing faded elsewhere: `/data/home/tmp/lumatv-nofocusdim-20261109/home-focus-smart-home-card.png`. Receipts, `gate/`, `rel/installed-7b442d73.json` and the rollback copy of `55c1832c` in `rel/backup/` are in the same folder. Not tested: standby wake after the install.

## Apple TV opens at once: Apple MFi kept, 2026-11-09 (not installed)

The lean profile's `share` group stubbed `/usr/sbin/mfi` (`com.webos.service.mfi`). Apple TV's LG provisioning verifies its MFi key through that service at every start: with the stub it retried every 5 s, mapped its window 51.7 s after connecting and opened on a "ProvisionRebootRequired" alert, which the 7 and 9 Nov checks (20 to 35 s waits) took for no window. `items.txt` now keeps the service; it is on demand and runs only when called. With the stub lifted for one launch the window mapped 1.3 s after the app connected, on the profile picker, and the stub went back. Receipts: `/data/home/tmp/lumatv-appletv-20261109/` (not in git).

A running set keeps the old bind until it reboots: `off` walks only the rows `items.txt` still has. To accept after the install: reboot, then `/usr/sbin/mfi` has no mount in `/proc/self/mounts`, and Apple TV maps its window within about 2 s with no "ProvisionRebootRequired" alert.

## TV checks, 2026-11-09 afternoon (no install)

Check-only session, 14:44 to 15:45 EST, on the installed ui 55c1832c, compositor 6cded4b2, sm 65f6ca69 and helper 30f067a6. Left in Active Standby, receiver off and unmuted at -22.5 dB, test events off, Do Not Disturb as found, lease released. Receipts: `/data/home/tmp/lumatv-tvcheck-20261109/` (not in git).

- Wake from Active Standby, twice, accepted: Active in 3.91 and 3.61 s, Quick Settings full at 5.45 and 5.2 s, Phone remote focusable and opening, first key drawn in 8.3 and 6.1 ms; no `at most` or `scene is full` lines. `w1*.json`, `w2*.json`.
- Camera pop-ups, asked to live: Front Door 705 ms, Back Door 784 ms (morning 0.42 to 0.49 s), Plant Room 473 ms. Cameras view: Bird 163 ms, Backyard 297 ms, both filling the frame; a fast switch logged a feeder failure and recovered. Office full view came up h264 896x512 at 20 fps, not 4K (the helper asked for h265 3840x2160; 4K on 7 Nov). `camera/cycle.json`, `camera/office-full.png`.
- Apple TV: the process runs (sleeping, 4 threads, 15 MB) but makes no window and Home stays in front, as on 7 Nov. `appletv/result.json`.
- Visual, accepted: dock rollover, Settings toggles without replay, the Temperature row, category fly-in (54 to 55 frames over 445 ms, largest gap 10 ms), Settings with the profile chip, the Home widgets focus-dim (`visual/home-widgets-focus-dim*.png`). Sound's summary says "TV speakers" while the route is `external_arc` (`visual/sound-summary-mismatch.json`). Idle Home: LG's 180 s timer brings the LumaTV saver first (panel 75 to 66), so Home's own 5 minute dim never shows. The Backyard camera tile is grey for the first seconds after Home returns (`gate/home-after-marquee.png`).
- Do Not Disturb accepted: the Quick Settings tile and its card, the pop-up's held OK and Snooze sheet by keys, the doorbell switch read-only. An OK held within 600 ms of a pop-up's arrival reaches Home and opens Edit Home. `dnd/`.
- 120 Hz gate, 3 cycles, panel 119.9 Hz: settings-scroll and keyboard pass; apps-grid (1 dropped, 1 over 20 ms), home-widgets (2, 1), quick (1, 1) and switcher (1, 1) fail, and home-dpad fails on one first frame of 346 ms (the others 6.9 and 12.9 ms). Marquee in front gets 120 Hz from the automatic policy (YouTube 60, Home 120). `gate/tvc6-*.json`, `gate/refresh-auto.json`.
- Smart home accepted: OK on the Back Door Light turned it on ("On · 100%" within 1.0 s) and off again; the colour sheet (held OK on a floor lamp) and the thermostat sheet open and close with nothing changed. `smart/`.
- Weather (Home Assistant, Pirate Weather): card and view in °F and mph with local hour labels. With no UV reading the view's first page shows "UV INDEX" over an empty value (the Details page shows a dash); the Details page's sunrise tile is an empty arc and the Feels-like tile's "Actual 72°" runs past its edge. `weather/`.
- Saver probes T1 and T6 pass (backlight 66 to 75 in 51 ms after a key). `saver/`.
- Untested: sensor history (no sensor is shared to the TV), 200 % text, the saver's weather row, storm and snow moments (no hook on the set), saver probes A to F, T2 to T5 and T7, the picker gate, the 15-app soak with its video, recording and recovery checks, the audio-format glyphs, the offline camera retry.

## Phone remote connects after pairing, 2026-11-09 (main dc5474e4, installed 14:04 EST)

The first real iPhone (Marquee 0.1.25, LumaRemoteKit 1.0.2) paired, then showed the TV as "off or out of reach": the TV welcomed each session, and the kit failed to decode the `welcome` because the receiver's `volumeMax` is 72.5 and the kit's `VolumeState.level`/`max` are `Int`. dc5474e4 rounds both to whole numbers (the protocol now says so). Helper-only install while the TV was on: `lumatv-helper` ea8e659b replaced 92dbac9c; compositor 6cded4b2, ui 55c1832c, sm 65f6ca69 and `tools/lumatv` 0473b152 unchanged. Twenty seconds later the phone's session was live (`live:true`, ESTABLISHED from 192.168.1.151). Receipts and rollback copy: `/data/home/tmp/lumatv-remotefix-20261109/`. `lumaremote`'s own `log::info!` lines (paired, connected, left) do not reach the TV's log; the helper does not install a `log` backend.

31aa3773, installed 14:30 EST (helper 30f067a6 replaced ea8e659b, the rest unchanged): the phone's `volume` action takes the receiver's half steps (41.5), as the receiver and the TV's volume bar show them. The state still rounds `level`/`max` for kit 1.0.2. Sending the exact half steps waits for a kit that decodes them as numbers (asked of the Marquee session, 9 Nov 14:33).

## Scene ceilings raised, 2026-11-09 (main 890cc3e8, installed 13:11 EST)

A client may now hold 512 layers, 256 groups and 64 motion tracks (were 256, 96 and 32), so Settings over Quick Settings over Home no longer runs out of groups. A frame still walks only the layers and groups there are, and the compositor's maps stay reserved for 112 groups and 56 tracks.

Installed by the standard cutover with Home in front and the receiver as found (on, TV input, -30.0 dB, unmuted): ui `55c1832c` (replaced `fd666b15`), compositor `6cded4b2` (replaced `63a10300`); sm `65f6ca69` and helper `92dbac9c` unchanged. On the set Quick Settings draws whole, Phone remote takes focus and opens on OK, the pop-up layout editor draws whole, and no `at most`, `scene is full` or `more than N` line was logged from 13:10:30 to 13:43:52. The most a walk through Home, Quick Settings, Settings > Remote & pointer > Phone remote and the layout editor held: 176 layers, 68 groups and 13 tracks, with Quick Settings up; Home at rest 97, 44 and 10; no refusals.

Frame gate at 120 Hz, the old build then the new, same scenarios, dropped frames / bursts over 20 ms. No load: Home d-pad 0/0 twice on both; Home widgets 0/0 twice, then 0/0 and 1/1. Under plugin load: Home d-pad 0/0 on both; Home widgets 0/0 and 2/1, then 2/1; a second load run 0/0 on both; Apps grid in three runs 2/1, 2/0 and 0/0, then 1/1, 1/1 and 3/1 (first frame about 1450 ms on both, follow-up (b)). Input picker three runs with no drops on both; the new build's third failed on burst end (183 ms against 180). p90 render per run 1.64-2.87 ms, mean 2.07 (old 1.71-3.09, mean 2.41). The drops are within the old build's spread between identical runs (0-2) and render did not rise, so the build stays.

Anonymous memory after the gates: compositor 43.2 MiB (old 41.8), ui 33.5-34.5 MiB (old 36.6-36.7); the two together hold 1.0-1.6 MiB less by Pss. Before the gates the compositor held 36.7 MiB (old 36.6). Not tested on the set: a wake from standby. Receipts and the rollback copies of `fd666b15` and `63a10300`: `/data/home/tmp/lumatv-sceneroom-20261109/` (`session.log`, `gate/`, `walk-*.json`, `rel/installed-890cc3e8.json`, `rel/backup/`, `A-quick.png`, `A-phone-opened.png`, `A-layout.png`).

## Quick Settings and Settings with room after a wake, 2026-11-09 (main 5ef54774, installed 11:28 EST)

After the 09:40 wake Quick Settings opened empty and Settings > Remote & pointer could not focus Phone remote; both logged `at most 96 groups`. Home's 16-tile dock kept a lit group per tile at rest (a sixth of the client's 96), and with the smart-home card's lifts and the wake's picker too few groups were left for a panel. The dock now lights only the focused tile; under Settings, the cameras' viewer or any full kind the dock and the smart-home card let their groups go until the kind leaves, and a panel short of room is drawn whole once they do, never as an empty sheet.

Installed by the standard cutover with Home in front and the receiver as found (external ARC, volume 57, unmuted): ui `fd666b15` (replaced `862b4cbf`); compositor `63a10300`, sm `65f6ca69` and helper `92dbac9c` unchanged. On the set Quick Settings draws whole, Phone remote takes focus and opens on OK, Home comes back with both cameras live, and no `at most 96 groups` was logged from 11:27:45 to 11:32. Not tested on the set: a wake from standby, the cameras' viewer and other full kinds. Receipts and the rollback copy of `862b4cbf`: `/data/home/tmp/lumatv-scenecap-20261109/` (`session.log`, `installed-5ef54774.json`, `qs-after-install.png`, `settings-remote-phone-focused.png`, `settings-phone-remote-opened.png`, `backup/`).

## Camera streams: one set, no duplicates, 2026-11-09 (ScryptedBridge dbacd9e, deployed 09:13 EST, no TV install)

The Reolink doors' RTMP streams declare no codec, so a pop-up's codec list skipped their prebuffered `sub.bcs` and the bridge dialled the unbuffered RTSP preview (3.7-7 s). The bridge now fills a missing codec from Rebroadcast's `prebuffer:detectedCodec` and, between streams of one size, prefers the prebuffered one (ScryptedBridge 0.2.6, 744 tests). The morning's `RTSP h264Preview_01_sub` in `prebuffer:enabledStreams` on Front Door 104 and Back Door 103 is out again; the settings before are in `/data/home/tmp/lumatv-cleanstreams-20261109/scrypted-before.json`.

Pop-up (light) is the smallest prebuffered stream and full view (native) the largest the set decodes, with no transcode: doors `sub.bcs` 640x480 and `main.bcs` 2560x1920 / 1920x2560, Plant Room 1280x720 and 2688x1520, Bird 640x360 and 1080p, Tool Room 640x360 and 1440p, Office `sub.bcs` and 4K H.265, Gym Stream 2 and Stream 1, Cat Feeder 720p and 1080p, Backyard Stream 2 and Stream 1 (both H.265; Stream 1 is held open by NVR recording). Downstairs Door (Ring) has no live prebuffer and shows stills. The doors' `ext.bcs` stays prebuffered: it is the Medium quality of the full view and Back Door's HomeKit remote stream. Pop-up to live: Front 0.71, Back 0.42, Plant Room 0.44, Backyard 0.43 s, Bird, Tool Room, Gym and Cat Feeder 0.42-0.45, Office 0.54 s (morning: doors 0.48-0.99, Plant Room 0.46). Back Door full view: 2560x1920 H.264 live 0.16 s after OK; Backyard full view H.265 live 0.17 s. Not tested: Office 4K full view, Ring live.

## Phone remote helper installed, plugin off, 2026-11-09 (main da90a3e8, installed 05:12 EST)

Helper-only install of main da90a3e8: `lumatv-helper` 92dbac9c (replaced 7cf3523c; installed at `payload/helper` and `/var/lib/lumatv/bin`). Compositor 63a10300, ui 862b4cbf, sm 65f6ca69 and `tools/lumatv` 0473b152 are unchanged. Two stale tests were fixed on the way: the HA fixture lacked the phone-remote entry (036205986) and the `ipc` endpoint count lacked its routes (da90a3e8); `helper/build.sh test` and the release build pass at da90a3e8. The plugin runner's root test needs a world-traversable `TMPDIR`, not a 0700 scratch dir.

On the set: `/v1/phone-remote` answers `on:false`, the `plugins` topic lists `phone-remote` as `off`, nothing listens on 18733, and Settings > Remote & pointer > Phone remote opens (receipt `/data/home/tmp/lumatv-smooth5-20261109/phoneremote-installed.png`). Not tested: enabling the plugin and pairing. Left as found: Home in front, receiver unmuted and in standby, Active Standby, lease released. Rollback copy: `/data/home/tmp/lumatv-smooth5-20261109/rm/backup/`.

## Unchanged first frame of a motion kept, 2026-11-09 (main 6f9df990, installed 04:17 EST)

Installed with the TV Active and the receiver muted (owner-approved, overnight), by the standard compositor cutover, in three steps: ui `114db6bb` (8dedc9a6, replaced `ee06b4fe`) at 03:39; compositor `0970cd28` (99ee6a4c, replaced `d3389603`) and ui `862b4cbf` (99ee6a4c, which also carries the phone remote 26099d23; replaced `114db6bb`) at 03:57; compositor `63a10300` (6f9df990, replaced `0970cd28`) at 04:17. Helper `7cf3523c` and sm `65f6ca69` unchanged. Receipts: `/data/home/tmp/lumatv-smooth5-20261109/` (`session.log`, `gate/`, `pop-after.json`, `rel/installed-*.json`, `phoneremote-plugin-off.png`).

Camera pop-up on 8dedc9a6, one test event per camera, seconds to the picture and to live video in the pop-up (752ab5f9 before): Front Door 0.12 and 4.15 (0.86, 2.48), Back Door 0.18 and 3.65 (0.80, 5.31), Plant Room 0.09 and 0.44 (0.27, 0.67), Backyard 0.07 and 0.46 (0.07, 0.73). Front and Back Door sit on "Connecting" for 2.05 s before their video. The input picker passed three runs (first frames 31, 33, 30 ms). The Apps grid under load, three runs, still fails follow-up (b): first frame up to 1442, 1256 and 290 ms (752ab5f9: 524, 230, 112), 0 drops.

Follow-up (a). The ring now has a `U` line per UI commit taken in (99ee6a4c): its arrival, ops and motions, whether a frame was wanted, the time since the last flip, and the queued and flowing state. With it, the d-pad's motion-start drop is the UI's first commit after a key: it starts its motions at progress 0, so the frame drawn from it owes 0 px yet was flipped as a frame of the motion, and the first moving frame, which misses the next refresh, counted as a drop. 6f9df990 keeps such an unchanged frame on screen without a flip when nothing moved before it (`kms/frames.rs`, `keeps_unchanged`). The picture and the time of the first moving frame are the same as before; the gate no longer counts an identical picture's flip as a motion frame.

Frame gate at 120 Hz, nine cycles per surface, dropped frames. No load: Home d-pad 2 on 99ee6a4c, then 1, 0 and 0 in three runs on 6f9df990; Home widgets 0 and 0. The one d-pad drop came on the first key after the install, whose commit carried 654 ops and took a 12 ms tick to plan; that cycle's first frame took 813 ms, and the third run's first cycle 65 ms (limit 50), so two of the three d-pad runs fail on first frame. Under plugin load (the tuner streaming about 10.5 Mbit/s, camera test pop-ups, a guide refresh): Home d-pad 1 (752ab5f9: 3), Home widgets 2 with one burst over 20 ms, then a pass (752ab5f9: 1). The widgets drops fall where a camera pop-up claims or releases the video window, with frames taking 13 ms to GPU done.

Settings > Remote & pointer > Phone remote opens with the plugin off and reads "Not available": the installed helper predates the phone remote. Nothing was enabled or paired.

Left in Active Standby, receiver in standby and unmuted, test events off, lease released.

## Home motion without frames drawn over waiting ones, 2026-11-09 (main 752ab5f9, installed 02:06 EST)

Installed with the TV Active and the receiver muted (owner-approved, overnight), by the standard compositor cutover and the helper path. Installed sha256 prefixes: compositor `d3389603` (replaced `301583e6`), ui `ee06b4fe` (replaced `e516e5dd`), helper `7cf3523c` (replaced `5848b62d`); sm `65f6ca69` and `tools/lumatv` `0473b152` unchanged. The ui and helper also carry `6938bc32` (the camera pop-up opens on a kept picture). Receipts: `/data/home/tmp/lumatv-smooth4-20261109/` (`session.log`, `gate/`, `rings/`, `rel/installed-752ab5f9.json`).

Frame gate at 120 Hz, nine cycles per surface, dropped frames / bursts over 20 ms, b6f72b77 then 752ab5f9 in two runs. No load: Home d-pad 87/39 then 2/1 and 2/1, Home widgets 7/5 then 2/1 and a pass (0/0), Apps grid 3/1 then 1/1 and 1/1. Under plugin load, one run (the tuner streaming 10.7 Mbit/s, camera test pop-ups, a guide refresh): Home d-pad 63/33 then 3/1, Home widgets 10/8 then 1/0, Apps grid first frame up to 1444 ms then up to 524 ms. Keyboard passed on both builds; the input picker passed on b6f72b77 and failed its one run on 752ab5f9 (burst end 189 ms against 180), not rerun. Nothing visual changed. The one or two drops left on Home widgets and the Apps grid with no load fall mid-motion (+0.14 s, +0.51 s) or on a burst's last frame and are not analysed.

Follow-up (a), the first frame after a still screen, in the pacer (`compositor/crates/lumatv-compositor/src/kms/mod.rs`). The d-pad's drops in A1 and AL1 include the first interval of the motion. In `rings/A1-home-dpad-m0-r2.ring.json` (compositor clock): after 442 ms of still screen, frame 2816 (25600 px) flips at 78398.094; the UI's next commit owes 0 px (frame 2817, drawn on damage at .105) and flips at .111; the first moving frame (2818: 820992 px, 109 draws) starts at .112, right after that flip lands, reaches GPU done 8.6 ms after its tick against an 8.3 ms refresh, misses .119 and flips at .128, 16.7 ms after the flip before. To make .119 it had to start by about .110, before the 0 px frame's flip landed. Until the pacer counts the frames as flowing, nothing starts it earlier: `next_frame_at` returns `None` while `flowing()` is false (not in a run, no pacer phase, or nothing presented for 1.5 refreshes), `draws_on_damage` is false while `pending_flip`, and the ticker falls back to the idle grid tick, whose budget (`min(typical, IDLE_TYPICAL_CAP_NS) + IDLE_LEAD_NS`) comes from the cheap frames before the motion. The ring does not record when the moving frame's commit arrived, so the first step is a ring line per UI commit (arrival time, draws, owed px) and one d-pad run. If the commit was waiting by .110, a UI commit with damage that arrives while not `flowing()` is drawn at once and queued behind the flip in flight (the existing `queued` path, which `after_waiting_frame` already protects), and only then, so the loop never spins with nothing owed. If it arrived only after the 0 px frame's flip, the UI's first commit after a key has to carry the first moved frame. Accepted when Home d-pad and Home widgets drop 0 with no load in two runs and nothing gets worse under load or on the other surfaces.

Follow-up (b), the Apps grid's first frame under load: in AL1 nothing flips from the digit key until a camera pop-up is released (+518 ms, +104 ms) or arrives (+215 ms); the cycle with no pop-up change drew its first frame at +10 ms (`rings/AL1-apps-grid-*.ring.json`). Taken with the camera pop-up work.

Left in Active Standby, receiver in standby, test events off, lease released.

## Network tuner with another app in front, 2026-11-08 (main b6f72b77, installed 23:33 EST)

Helper `9287d135` (replaced `d40ed35e`) installed at 23:33 EST with the TV Active and Marquee playing in front, by the helper path alone: compositor `06313632`, ui `c3f161dd`, sm `65f6ca69` and `tools/lumatv` `0473b152` unchanged, Marquee in front and playing throughout. Before it, with Netflix in front, a tune of 2.1 returned the "did not respond" slate (`repro.ts`, `repro-slate.png`, `repro-helper.log`).

Accepted on the TV at 00:08 EST over Marquee playing: a 20 s tune of 2.1 from BeastNAS carried MPEG-2 video at 1280×720 with AC-3 5.1 and stereo (mean -33.6 dB), its picture 1.6 s after the request (`verify/host-2.1-ffprobe.txt`, `verify/host-2.1-frame.png`); `/status.json` named the client while it ran and no one after; the tuner's pipeline held only `ADTU` and `SDEC`, Marquee's kept its decoders, main scaler and main sound (`session.log`, `verify/host-*.jpg`). The iPhone's Marquee tuned 5.6, 11.2 and 11.11 over the same app with pictures in 1.4 to 3.1 s (`verify/helper-tuner-lines-2335.txt`), and the TV's last channel stayed `1_32_2_1`. DockDown's bundle from the same commit then put its own build of the helper, `5848b62d`, in place; with it, in Active Standby at 00:42 EST, 2.1 again carried MPEG-2 1280×720 and AC-3, its picture 1.8 s after the request (`verify/5848b62d/`). Untested: Live TV taking the tuner mid-stream, Marquee's sound by ear. Receipts: `/data/home/tmp/tuner-awake/`.

Accepted with Netflix in front on helper `5848b62d` (2026-11-09 00:50 EST): Jurassic World: Dominion playing 3840×2160 23.976 Dolby Vision on the main decoder, a 20 s tune of 2.1 from the host answered in 0.03–0.06 s with MPEG-2 1280×720 and AC-3 5.1 and stereo and a decoded picture; Netflix stayed in front and kept playing; `/status.json` named the client during and no one after. Receipts: `/data/home/tmp/tuner-awake/netflix-4k/`. Left in Active Standby, receiver off.

## Dock Down and Quick Settings without scrolling, 2026-11-09 (main b6f72b77 with e791d5fb, installed 00:38 EST)

Installed with the TV Active and Marquee in front (owner-approved), by the standard compositor cutover and the helper path; Marquee was in front when the lease was released. Installed sha256 prefixes: compositor `301583e6` (replaced `06313632`), ui `e516e5dd` (replaced `c3f161dd`), sm `65f6ca69` and `tools/lumatv` `0473b152` unchanged, helper `5848b62d` (replaced `9287d135`; the same source as b6f72b77, a different build). Bundle `/data/home/tmp/lumatv-ready-b6f72b77`, receipt `installed-b6f72b77.json` in the bundle.

Accepted on the TV: Home dock focus on top-row tile 8, Down lands on tile 15, the last of the bottom row (`visual/dock-down-before.png`, `visual/dock-down-fix.png`); Quick Settings over Marquee shows the signal chip and clock on one row, 1.5-times avatars and every tile with no scrolling (`visual/qs-profiles-noscroll.png`), all under `/data/home/tmp/lumatv-smooth3-20261107/`. Untested on the TV: the receiver tile (the receiver was off), 200 % text (the list scrolls by whole rows there; the tile set needs about 2000 px).

## Quick Settings flush right and signal chips install, 2026-11-08 (main bcda7804, installed 22:29 EST)

Installed with the TV Active and Netflix in front (owner-approved interruption), by the standard compositor cutover and helper path; Netflix relaunched after, lease released. Installed sha256 prefixes: compositor `06313632` (replaced `108414af`), ui `c3f161dd` (replaced `8ba48ab2`), sm `65f6ca69` (unchanged), helper `d40ed35e` (replaced `a0d0c3d1`), `tools/lumatv` `0473b152` (unchanged). Gates at bcda7804: uitest, comptest, helpertest, release. Receipts: `/data/home/tmp/lumatv-ready-bcda7804/`.

Accepted on the TV (`visual/qs-over-netflix-bcda7804.png` in `/data/home/tmp/lumatv-smooth3-20261107/`): over Netflix's profile picker the sheet stands 40 px from the top, right and bottom for the screen's height, and the signal line is one sync chip (`96 Hz`) under the title. Untested on the TV: the size, frame-rate and range chips during playback, an HDMI input's Game Optimizer readings and VRR chip, the Home dropdown after this change.

## Do Not Disturb and camera snoozes install, 2026-11-08 (main 9f6414cc, installed 21:06 EST)

Installed with the TV Active and Netflix in front (owner-approved interruption), by the standard compositor cutover and helper path; Netflix relaunched after, receiver left on at -23.5 dB, DND off, no snoozes, test events off, lease released. Installed sha256 prefixes: compositor `108414af` (replaced `5150771a`), ui `8ba48ab2` (replaced `abb8d680`), sm `65f6ca69` (unchanged), helper `a0d0c3d1` (replaced `3f14761a`). Gates at 9f6414cc: uitest, helpertest, comptest (816 passed), release.

Accepted on the TV (`dnd-check.json`, `dnd-check-run2.json`, `visual/dnd-*.png` in `/data/home/tmp/lumatv-smooth3-20261107/`): a Front Door test event with DND on is held (`held: dnd`) and recorded as missed; with DND off it shows (over the screensaver as its event line); a camera snooze holds the next event from that camera; the status bar shows the circle-minus mark with `1h`, and the bell-off mark for a snooze only. An event held by DND still arms that camera's per-kind cooldown, so a repeat of the same kind within the cooldown after DND ends shows nothing. Untested on the TV: the Quick Settings tile and duration card by remote, the pop-up's Snooze key and sheet by remote, held LG-feed toasts, the doorbell switch, receiver Tests B and C.

## Receiver kept on after LG saves its speakers, 2026-11-08 (main 81ab0161, installed 20:05 EST)

Helper `3f14761a` (replaced `3d57f9ba`) installed at 20:05 EST with the TV Active and Netflix in front; helper restart only, no compositor cutover, Netflix stayed in front, receiver left on at -19.0 dB. Compositor `5150771a`, ui `abb8d680`, sm `65f6ca69` unchanged. The keeper logged at start: sound output `external_arc`, receiver kept on with the screen. Tests A/B/C not yet run. Receipts: `/data/home/tmp/lumatv-ready-20261108/`.

LG saves `soundOutput` `tv_speaker` about a second after the receiver leaves ARC while the screen is on (the TV's syslog, 2026-11-07 22:07:28 and 22:15:09). The plugin took that saved value for the owner's choice, so no wake, start or keeper sent a power command and nothing was logged. LG's own CEC wakes the receiver only while its saved output is ARC (`Last ARC(1)` at 12:28 woke it, `Last ARC(0)` at 09:51 did not). 81ab0161 remembers the receiver output in `receiver-output.json` through LG's own switch, treats a start with the screen on as a wake, and keeps retrying every `receiver.powerOnMs` (5 s), doubling to `maxBackoffMs` (30 s), while the screen is on.

The receiver's settings, read over HTTP and left unchanged: Network Control Always On, HDMI Control On, ARC On, TV Audio Switching On, Power Off Control All, Auto Standby, ECO and Power Saving off.

Not installed: the TV was in use (Active) from 13:38 to 15:10. The prebuilt helper `3f14761a` (replaces `3d57f9ba`; compositor, ui, sm and tools/lumatv stay f4c0ffa8's), its install and the wake, standby-while-on and cold-start checks are in `/data/home/tmp/lumatv-ready-20261108/`. Untested on the TV: all of it, and a real power cut.

## Watch-bug fixes install, 2026-11-07 (main f4c0ffa8)

Main f4c0ffa8 installed at 22:05 EST from the prebuilt bundle in Active Standby by the standard compositor cutover and helper path; left in Active Standby. Installed sha256 prefixes: compositor `5150771a` (replaced `6b18d2dd`), ui `abb8d680` (replaced `e9cc2bb2`), sm `65f6ca69` (unchanged), helper `3d57f9ba` (replaced `a977eee7`). Brings the Settings-over-quick-panel fix (96797d97), the receiver keeper (3ad4ab98) and pop-ups without a hardware video window over a foreground app (f4c0ffa8). Untested on the TV: all three. Receipts: `/data/home/tmp/lumatv-smooth3-20261107/session.log`, bundle and rollback binaries `/data/home/tmp/lumatv-ready-20261107/`.

## Tuner busy slate install, 2026-11-07 (main f5f3a2b4)

Main f5f3a2b4 installed at 15:43 EST by the standard compositor cutover and helper path, with the owner watching: a LumaTV toast before each step, the receiver and input left alone, Home in front before and after. Installed sha256: compositor `6b18d2ddbf25f8267438525f458aeb250b2afd81c513a0354e9107444ed4a23b` (unchanged), ui `e9cc2bb27541ff5b0907062d967bd78c0fc287a0f071cd2961a34dafd74e347e` (replaced `8eb3c7f1`), sm `65f6ca69` (unchanged), helper `a977eee76c42013602bb45e766e7e951bd2f55c7e04842ec8e721a4e0775efe2` (replaced `f08140a1`). Left on, at Home, receiver off and unmuted at -37.0 dB, test events off. Receipts: `/data/home/tmp/lumatv-smooth3-20261107/`.

- Dock titles accepted: the top row's above its icon, the bottom row's below. `visual/dock-*.png`.
- Camera pop-ups accepted, one test event each with test events switched off again after: Front Door portrait at 330x440, Back Door landscape at 520x390, both on the main video window. `visual/popup-*.png`, `session.log` (camaspect lines).
- Tuner busy slate accepted: with BeastNAS holding 2.1, a request from another address got 200 and 6.02 s of MPEG-2 1280x720 with two AC-3 tracks reading "Tuner busy / Plex is recording College Football: Alabama Crimson Tide at LSU Tigers on 2.1 WSB-HD", then the end. `/status.json` named the holder (`192.168.1.69`, `Plex`, 2.1 WSB-HD) while held and `{"holder": null}` before and after. A second request from the holder's own address takes the tuner over instead, as before. `tuner/`.

## Batch2 install, 2026-11-07 (main ca5da42c)

Main ca5da42c's helper installed at 10:30 EST by the standard helper path; the set was taken from Active Standby, put back into Netflix and Active Standby at 10:47, the receiver left off, unmuted, at -37.0 dB. Installed sha256: helper `1971c3e01ba8dc378abaa959d09e20932c4ef24a335cf37ff0770c9f469698a5` (replaced `5232eb4f`); compositor `e4a5f6dc`, ui `9e491f5d`, sm `65f6ca69` unchanged. Receipts: `/data/home/tmp/lumatv-batch2-20261107/`.

- Tuner slate, ffmpeg from the server: accepted. With the next two slate pictures sent behind the first, the first picture comes 0.010 to 0.022 s after the first byte on 2.1 and 5.1, three runs each (0.46 to 0.58 s before). `tuner/`.
- Visual: dock focus rollover, the Home & look Temperature row and Settings toggles (no replay after scrolling) accepted; idle Home went to the dimmed clock saver after the 5 minute timeout, panel 75 to 67. Settings category fly-in untested: a 1.3 s screenshot cannot catch the motion. `visual/`.
- 120 Hz frame gate: fails 6 of 7. Quick settings passes; Home d-pad first frame 773 ms, Settings scroll and the Apps grid 2 frames over 20 ms, keyboard 112 over, picker burst end 194 ms (limit 180), Home widgets 15 over. `gate/b2-*.json`.
- Weather card (HA source, units, hour labels), the full camera viewer (Backyard, Bird and Office live in 0.08 to 0.5 s, all filling the frame, no failure lines), and the thermostat and colour sheets accepted. Sensor history untested: no sensor tile on the card. `visual/`, `camera/`.
- Soak: 14 of 15 dock apps came to the front in 0.5 to 3.4 s and closed; Apple TV ran but made no window. Compositor failures 0, helper pid unchanged, no helper failure lines. `soak/result.json`.
- Self-heal: ui.refusals 0, no `compositor refused:` or `scene is full` lines. Home widgets focus-dim screenshot: `visual/home-widgets-focus-dim-inside.png`.


## Morning install, 2026-11-07 (main 1dd11322)

Main 1dd11322's helper installed at 09:40 EST by the standard helper path, the set woken from Active Standby into Netflix and put back there at 09:56, the receiver muted while on and left off, unmuted, at -37.0 dB. Installed sha256: helper `5232eb4fbd8340039f10d14cf56e3c00028b7c834102a44850cc399fbb1ca0bb` (replaced `568e66d6`); compositor `e4a5f6dc`, ui `9e491f5d`, sm `65f6ca69` and lumatv-jpeg unchanged. Receipts: `/data/home/tmp/lumatv-morning-20261107/`.

- Tuner slate, ffmpeg from the server on 2.1 and 5.1: not faster. The video PES now carries its length (30034 and 31038 bytes) and is whole 3 ms after the first byte, but the first picture still comes 0.55 to 0.81 s after it (0.59 to 0.66 s before). FFmpeg's MPEG video parser ends a picture only at the next picture's start code, and the helper sends the slate's second picture 0.54 to 0.80 s after the first. `tuner/`.
- Tuner refusals: six asks for 2.1 from a second peer while the first held 5.1 logged "all tuners in use" once and then "asked for 2.1 5 more times in 0.8 s"; 5.1 kept streaming. `tuner/refusal.json`.
- Camera resume, Backyard, 3 rounds of 20 s: the picture stood 2.30, 0.71 and 0.70 s at the hand-off to live. The end is seen 250 ms after the recording's last picture; live's first picture follows about 0.45 s later. In round 1 the end reached the full view 2.0 s after it was seen [INFERENCE: `read_stream` waits for the bridge's answer to `/v1/playback/stop` before it publishes "stopped"]. Backyard's live stream also froze 3.8 to 4.0 s at a time, one picture per key picture, while its RTP lost packets: 257 to 478 lost and 12 to 17 pictures a second per view, against 0 lost and 24.9 a second overnight; the live path is unchanged since then. `camera/`.
- Self-heal: `ui.refusals` 0, no "compositor refused:" or "scene is full" lines, compositor failures 0.
- Untested: the visual checks (dock focus rollover, Settings toggles, Home & look Temperature row, category fly-in, idle Home dim, audio glyphs beside the volume bar), the 120 Hz frame gate, the weather card, the cameras cycle, the Smart home sheets, the 15-app soak and the focus-dim screenshot. The weather card's storm and snow moments have no ctl hook.


## Overnight install, 2026-11-07 (main 6fd2a63d)

Main 6fd2a63d installed at 00:50 EST by the standard path, the set woken from Active Standby with Netflix in front. It carries the format badge waiting for the real size and a recording ending where its window does (6fd2a63d). Installed sha256: compositor `e4a5f6dcc192c0324cd3de74a91b2767f4df5358460755f25fad6e62706d4365`, ui `9e491f5dd6f40be1511b51f3f83e4a9167caa233f0cfea33e7983c403c2d5e31`, helper `568e66d64fea027c13863c05a0a9ef8afa3e8c64b751b578acb6d6c6294eb4d9`; sm `65f6ca69`, lumatv-jpeg `8b6d65a8` and `tools/lumatv` `0473b152` unchanged. Replaced: compositor `66c65cc6`, ui `35eb2e98`, helper `e26b0377`. Receipts: `/data/home/tmp/lumatv-overnight-20261107/`.

- Live TV, 69-6 (704x480 interlaced): the badge shows SDR alone, for 3.0 s.
- Cameras, Backyard (88), two rounds of OK hold, about 3 s, then Play, watched 20 s: both played the recording and went on into live about 7 s after Play, 0 failures. Round 2 ran the recording to 7.1 s and was live 0.5 s later; in round 1 the recording ran dry 4.6 s after Play and the picture stood about 2.3 s (between 1.9 and 2.8 s) before live.
- Settings: the focus plate on the rail and the profile chip beside the title.
- Self-heal: `ui.refusals` 0; no `compositor refused:` or `scene is full` lines.
- Left as found: Active Standby with Netflix in front, the receiver off at -37.0 dB, unmuted, compositor failures 0.

Open: the early hand-off to live does not fire when the bridge runs out of recording before the window's end. Live starts about 7 s after Play in both rounds whatever the recording did, so a recording that runs dry earlier leaves the picture standing until then.

The receiver ignored `MUON` on the HTTP command page (200, still unmuted); telnet on port 23 muted it.

## Follow-up install, 2026-11-06 (main c80e8555)

Main c80e8555 installed at 23:35 EST by the standard path, the set woken from Active Standby with Netflix in front, which was relaunched afterwards. It carries the format badge's glyph marks (595cd907), OK holding live on its last whole picture (c155115d), Home widgets saying a width of its own (7c0acb07) and the map tests (c80e8555). Installed sha256: compositor `66c65cc64ddc476f823bd8cc310c5b652b486644001e52c95bded859df3a7e03`, ui `35eb2e98fc2ba111094baa36222e5b2724de7670a0d242956e7954acb62cc1c8`, helper `e26b037794a2d4a73f0e9e8703238a70a1b2171712838fb7aa40bc14ee432b9d`; sm `65f6ca69`, lumatv-jpeg `8b6d65a8` and `tools/lumatv` `0473b152` unchanged. Replaced: compositor `d60bff98`, ui `440a800c`, helper `f042de19`. Receipts: `/data/home/tmp/lumatv-followup-20261106/` (`session.log`, `installed-hashes.json`, `as-found.json`, `as-left.json`, `format/`, `toast/`, `camera/`, `widgets/`, `selfheal.json`, `gate/`; rollback copies in `backup/`).

- Format badge over Home, `show toast format:` with `uhd,dolby-vision,atmos`, `fhd,sdr,pcm`, `hd,hdr10,dts,5.1` and `uhd,120hz,hdr10plus,dolby-truehd,7.1`: one pill 44 px high, 40 px in from the top and the right (278, 210, 274 and 418 px wide), glyph marks and the Dolby logos, up for 2.97 to 3.02 s. Live TV (69-6) showed FHD and SDR in the same place for 3.1 s.
- Toast `Recording saved|Front door`: a 320 by 100 pill at the bottom centre with a Home card's glass (fill 55,50,70 against the clock card's 52,47,69) and text as sharp as the card's (99th-percentile edge step 0.967 against 0.958).
- Cameras, Backyard (88), five rounds: OK held within 0.09 s on a clean picture each time (no green, unchanged 3 s later); OK again played on as the recording (H.265) after 0.47 to 1.25 s with 0 pictures lost.
- Settings › Home & look › Home widgets › Show: the Show and Order labels draw; Clock and Smart home read "7 of 12 columns" and Weather "5 of 12 columns", with no size lit.
- Self-heal: `ui.refusals` 0 throughout; no `compositor refused:` or `scene is full` lines in the RAM log, `compositor.log` or `shell-rust.log`.
- `gate.sh rust` format: PASS (first 90 ms, drawn +43, GL errors 0). 120 Hz frames gate, format, 3 cycles: PASS (panel 119.9 Hz, first frame 11.8 ms, burst end 237 ms, p90 render 1.67 ms, none dropped).
- Untested: an HDMI input's sound line (no HDMI source is connected; HDMI 2 is the receiver).
- Left as found: Active Standby with Netflix in front, every plugin on, the receiver off at -37.0 dB, unmuted, input TV, the theme and profile files byte-identical, compositor failures 0.

Findings:

- Live TV's 69-6 is 704x480 interlaced, yet the badge said FHD. videooutputd's first status for the new video reports 1920x1080 with frame rate 0 and no video info, and `size.or(self.size)` in `badge.rs` keeps that FHD when the real size arrives, which below 720 lines has no mark.
- Played on from a hold, the recording stops near the moment Play dialled it. Round 5 (held 6.1 s): the position stopped 7.7 s in, at 23:45:02.26 on the bridge's clock, against the dial at 23:45:02.51 on the set's; the picture stood for about 9 s, the helper ended the session ("the stream went quiet", 18.1 s after the dial) and the view went live 19.5 s after Play. Round 4 ended the same way, 16.3 s after the dial; rounds 1 to 3 were closed within 10 s of it. [INFERENCE] The bridge's recording ends at the time it is asked for rather than running on into live.

## Combined install, 2026-11-06 (main 43e68615)

Main 43e68615 installed at 22:15 EST by the standard path over Live TV, which was relaunched in front afterwards. It carries the volume fix (90229a84), the highlight self-heal (191cbbe0), the switched-off controller (f606415f, below), the camera OK pause (a98bf5df) and the format badge (3dfcfb8a, 43e68615). Installed sha256: compositor `d60bff985665f1b03b3bcb1a193868ddc9db6e5a42f19d29eafaaa49ab0f16ca`, ui `440a800c9c2647e2f87a52365291a4d9d6ce04b692d246e295d66e09155cfa26`, helper `f042de1921cdf35a142ab61b92bc098f1e7258c206b39c29fff84ba1c9e0a66b`; sm `65f6ca69` and lumatv-jpeg `8b6d65a8` unchanged. Replaced: compositor `87ef3b24`, ui `f6c19d64`, helper `e74688a8`. The app's leftover `payload/padguard/` was removed; `50-padguard` is absent. Receipts: `/data/home/tmp/lumatv-combined-20261106/` (`session.log`, `installed-hashes.json`, `as-found.json`, `as-left.json`, `selfheal/`, `vc-fix/`, `vc-lat/`, `pad/`, `camera/`, `format/`, `gate/`; rollback copies in `backup/`).

- Self-heal: Home, then Settings › Home & look › Home widgets (Show and Order) and back with remote keys: `ui.refusals` 0 throughout and no `compositor refused:` or `scene is full` lines; the profile chip, focus plates and row plates drew on every page.
- Volume, receiver plugin on: three taps down, two up, a 2 s hold and mute twice moved the receiver with no overshoot; the bar matched all six, CEC sent no volume steps (two mute), and the bar showed mute and its release. Key to bar 9.2 ms median, 12.6 ms max (n=10), against 12.6 ms (n=20, f802ddd2) and 10.0 ms (n=12) before the fix.
- Controller, pad off: the compositor logged `event9` "sticks at the ends of their ranges, no report yet: centred", and `EVIOCGABS` reads 128 on ABS_X, ABS_Y, ABS_RX and ABS_RY (0 before the install). With Netflix in front for 60 s the node gave no reports and nothing scrolled.
- Cameras: OK holds the full view with the pause badge centred and "Paused" in the pill; OK again plays on (Backyard, which records: from the hold, "Recorded"; Bird, which does not: back to live). Down opens all cameras on the camera shown and Back closes; when the controls have hidden, the first Down only brings them back. No `HW jpg fail` in the log or dmesg.
- Backyard's first hold showed a broken picture, its lower half green, then blocks on playing on; the helper logged that recording as H.264 with 50 pictures lost. A second hold got H.265, lost none and drew clean.
- Format badge: `show toast format:uhd,dolby-vision,atmos` over Home drew "4K · Dolby Vision · Dolby Atmos" at the top right and left within 6 s; Netflix's Meridian page (its preview in Dolby Vision, 3840×2160) showed "4K · Dolby Vision" 10 s after launch; Live TV showed "FHD · SDR". `gate.sh rust` format: PASS (first 110 ms, drawn +61, GL errors 0). 120 Hz frames gate, format, 3 cycles: PASS (first frame 11.2 ms, burst end 236 ms, p90 render 1.87 ms, none dropped).
- After the Dolby Vision page `DE2VSYNC` ran at 240 a second while `osd_irq` stayed at 120, so gate.py's panel check refused to start; a few seconds of Live TV brought `DE2VSYNC` back to 120.
- Untested: the pad switched on (Netflix navigation with it, GeForce NOW taking it); a Dolby Vision film played, beyond its preview.
- Left as found: Live TV in front, every plugin on, the receiver on at -37.0 dB, unmuted, input TV, the theme and profile files byte-identical, compositor failures 0.

## Switched-off controller centred, 2026-11-06 (main f606415f, installed with 43e68615)

Compositor change only (`input.rs`): a game controller whose four stick axes all sit at an end of their ranges when the compositor opens it gets a centred report written into its node. Read on the set at 21:13 to 21:23, before the change: the receiver (054c:09cc, `usb 8-1`, device 035) with its pad off since 18:56, `event9` at LX=LY=RX=RY=0 of 0..255, no reports on `event9` or `hidraw0`; `event9` held by `surface-manager` and the compositor only; `/var/lib/webosbrew` made anew 2026-10-30 21:00, so `50-padguard` and `padguard.py` are gone and no `/tmp/padguard.log` exists. TV check: the combined install above.

## Plugin isolation, the Receiver link 2026-11-06 (main 5acdf16a)

Main 5acdf16a installed at 18:30 EST by the standard path; the set was woken from Active Standby for the session and returned to it. Installed sha256: compositor `87ef3b2466b7b25ba2df64610bd288bf7224379dc20a3008ed9e9af338be27f8`, ui `f6c19d64347d8feceaf2466770a9904ad84b73eccee15f6a1fd69e45d3127e3a`, helper `e74688a88d94382784a32669a954d159be177d25b792d2b271f8ef42a9ab356e`; sm `65f6ca69` unchanged. Replaced: compositor `1ef99f70`, ui `366a165c`, helper `4e660ad6`. Receipts: `/data/home/tmp/lumatv-plugin-session-20261106/` (`session.log`, `installed-hashes.json`, `checks.json`, `cycle-*.json`, `idle-*.txt`, `latency*.json`, screenshots).

- Each plugin's thread runs under `plugins::guard`: a panic stops that plugin alone, its switch stays on with "Stopped by an internal error: …" under it, and it retries after 30 s, doubling to 30 min. Not covered: threads a plugin spawns itself, a stack overflow or a panic while unwinding (both still end the helper), and the 32-thread HTTP pool.
- Every plugin switch (denon-receiver, scrypted-cameras, home-assistant, live-tv-tuner, guide-data, ble-proxy, tv-sensors) was switched off, reached again and switched on with remote keys from Home: gear, All settings, rail, tab, link, switch, then the question's second answer. While the receiver plugin is off, the Sound page shows the Receiver link as "Off" and "Receiver plugin is off" under Receiver volume.
- Off: the camera tiles and status icon leave Home and `/v1/cameras/event` answers 409 `off` with no pop-up; Home Assistant's card leaves Home and the weather falls back to the ZIP; the tuner's discovery port refuses; the guide settings answer 404; with only the BLE proxy off the TV sensors stay in HA (one 13 ms reconnect at the switch); with TV sensors off their entities have no state in HA. On again, each comes back, with the same HA entity ids.
- With the receiver plugin off, the volume keys step the receiver over ARC (-42.0 to -41.5 dB and back) and show the bar. With it on, key to bar is 20.8 ms median (n=2, poll bounds 11–21 ms) against 12.6 ms (n=20, f802ddd2). One tap read +0.5, +1.0, then +0.5 dB at the receiver within 0.4 s, ending on the bar's level.
- Idle Home for 60 s (liquid glass, the IdleFollowups method), before → after: compositor 5.82 → 4.96 % and 182 → 207 MB, ui 3.89 → 3.53 % and 56 → 52 MB, helper 1.21 → 1.05 % and 45 → 34 MB, flips 20.1 → 18.9 a second.
- No LumaTV crash records or LG crash reports since the first plugin install (13:35); compositor failures 0; helper and compositor not restarted since the install.
- Left as found: Active Standby with Home in front, every plugin on, theme files byte-identical, the receiver off at -42.0 dB, unmuted, input TV.

## Denon receiver plugin 2026-11-06 (main 6e902567)

Main 6e902567 installed at 17:46 EST, the set in Active Standby (`tv-first-light.sh deploy`, cutover disable/install/probe/enable, helper staged in `payload/helper/`, `lumatv helper start`). Installed sha256: helper `4e660ad60eab330477ec0930eeea234d9cf56f4b4618c4491d55664e050e92da`, ui `366a165c5ade44a7ed1dcc0e8f0639c80fb4e9ba27205420903d63a5642d5558`; compositor `1ef99f70` and sm `65f6ca69` unchanged. Replaced: helper `14994b99`, ui `6ec9b73b`. Receipts: `/data/home/tmp/lumatv-plugin-denon-20261106/` (`session.log`, `installed-hashes.json`, `migration.txt`, `checks.json`).

- Migration: `denon-receiver` is approved in `plugins/enabled.json`, its settings hold 192.168.1.93:8080, `base.receiver.json` is gone; the plugin reads `connected` and the receiver topic `enabled`.
- Switched off: plugin `off`, receiver topic `enabled:false`, the settings page answers 404, no socket to the receiver. Switched on again: `connected`, same address.
- The receiver was off (-42.0 dB, unmuted, input TV) throughout and was left that way, the plugin on.
- Untested on the TV: receiver volume steps and key-to-receiver latency (receiver off; not powered on), and the volume keys changing the TV's own volume while off (panel off; host test only).

## Saver sources follow their plugins 2026-11-06 (main ce52bdf4)

The helper from ce52bdf4 installed at 16:53 EST, the set in Active Standby (staged in `payload/helper/`, `lumatv helper start`); compositor, ui and sm unchanged. Installed sha256: helper `14994b9912877ce9bd635b58265a746b4860952e5f4b755746c4fa70700916bc`. Replaced: helper `203e514b`. Receipts: `/data/home/tmp/lumatv-plugin-saver-20261106/` (`session.log`, `installed-hashes.json`, `*-state.json`, `*-crop.png`).

- Saver with every plugin on (`b-saver-all-on`): the date and Home Assistant's alert "Login attempt failed" as a notice; the weather from `weather.pirate_weather`.
- Home Assistant switched off while the saver was up (`c-saver-ha-off`): the notice is gone within 10 s, the weather's place is the built-in ZIP, no Home Assistant cards or notes are read.
- Switched on again under the saver (`d-saver-ha-on`): the notice and the entity's weather are back.
- Left in Active Standby with Home in front, every plugin on, the receiver off at -42.0 dB and unmuted (muted while the panel was on).
- Untested on the TV: the cameras' saver lines leaving at the Cameras switch (host test only), and the BLE proxy's switch (host tests).

## Home Assistant plugin fixes 2026-11-06 (main a6c0acf9)

Fixes the three findings below. Installed by the standard path, the set in Active Standby: the bundle from ce38b9c6 at 16:25 EST (cutover `disable`, `install`, `probe`, `enable`), then the helper from a6c0acf9 at 16:30 (staged in `payload/helper/`, `lumatv helper start`); a6c0acf9 changes only the helper and the changelog. Installed sha256: compositor `1ef99f702661155ac844a8679cdee94bba215217082b55811ee6e9d0d28d2406`, ui `6ec9b73b13e1ddbadf983d9fea8aabea1c36684a7b58a2199f41c8b691115d4f`, sm `65f6ca69` (unchanged), helper `203e514bd7f680a5acaa63b5ee8ba560e71163c3f268c8b7c3ae23fd23f5d414`. Replaced: compositor `281a2469`, ui `e1b629f9`, helper `9e400b16`. Receipts: `/data/home/tmp/lumatv-plugin-ha-20261106/fixes/` (`session.log`, `installed-hashes.json`, `old-keys-log.txt`, `i-*`, `i-check.png`).

- Black strip: the plugin switched off while the saver was up left the strip black after the saver went (`g-*`, before the fix). The floor draws stack 0 on its own, and an image layer the frame as a whole did not show had no texture yet. With the fix (`i-off-display.png`) the built-in Atlanta strip shows its icons and temperatures after the saver; `ctl pageprobe off` changes nothing.
- Badge: on again (`i-onagain-display.png`) Pirate Weather is back and the bell shows 1, `ui.home.unread` 1 with the topic holding 1 alert; off, 0 and 0.
- Warnings: after the helper start the log has `helper.json: cameras.enabled …` and `helper.json: onhome.enabled is ignored …` once each.
- Left in Active Standby with Home in front, the plugin on, the receiver off at -42.0 dB and unmuted (muted while the panel was on).
- Untested: the plugin switched on while the saver is up, and the off switch while awake on this build.

## Home Assistant plugin 2026-11-06 (main 44458c3d)

The `home-assistant` switch (e22fb982) and the Plex account without its Photos hand-off (44458c3d). Installed 15:23 EST from 44458c3d (origin and forge main) by the standard path: the bundle with cutover `disable`, `install`, `probe`, `enable`, the helper staged in the app's `payload/helper/` and `lumatv helper start`; `tools/lumatv` (`0473b152`) and the packaged Home Assistant program (`56a01d79`) unchanged. Installed sha256: compositor `281a2469e0754d77aa0afc14073541cbe325b281a20319e8bd21cf3f2c00ba99`, ui `e1b629f9334882492640295ccb7c83d4e731e391f9e880d924752db597f584ba`, sm `65f6ca69eb6da66cbfb139817803d0c1e01b03931fe373894b123c3f64df13da` (unchanged), helper `9e400b16dea6a059581a6e97f8da63559025b7256ef445f164278deb0ada7eb3`. Replaced: compositor `0dff2ac1`, ui `c9628a95`, helper `f0413e04`. Receipts: `/data/home/tmp/lumatv-plugin-ha-20261106/` (`session.log` from 15:21, the PNGs named below).

- Migration: the first start approved `home-assistant` in `plugins/enabled.json` and wrote `ha/plugin-migrated`; helper.json (still `onhome.enabled: true`) and `ha/link.json` are unchanged.
- On (`on-home.png`): the Smart home card with its camera tiles and the Back lamp, Pirate Weather (`ha:weather.pirate_weather`). On Home connected with 46 controllable, the program connected, `ha.link` connected with 1 holder, HA's `binary_sensor.lumatv_connected` on.
- Off through `POST /v1/plugins/home-assistant/switch` (`off-home-awake.png`): within 4 s nothing listens on 6054, the program has ended, `ha.link` is off with 0 holders and the TV holds no connection to Home Assistant; the weather is the built-in Atlanta (30311); Home has no Smart home card and no alert badge. HA's `binary_sensor.lumatv_connected` went off at the switch. The ESPHome device (BLE proxy and TV sensors) kept its 6053 connection and reported at 15:26:54, after the 15:26:06 switch.
- On again with the entry's `approve` (`on-again-home.png`): the program connected at once, On Home after 35 s (the integration's redial) with 46 controllable, `ha.link` 1 holder, Pirate Weather and the Smart home card back, `plugin.home-assistant.notifications` holding its 1 alert.
- Plex (`plex-page.png`): the page says Signed in as nphilip89 with BeastNAS and has no Photos row; `plex.account` is `signed-in`.
- Left in Active Standby with Home in front, the plugin on, helper.json, `settings/*.json` and the theme files byte-identical to before (enabled.json gained only the `home-assistant` switch), the receiver off at -42.0 dB and unmuted as found (main zone and HEOS muted through HA while the panel was on).
- Untested: the Settings switch pressed with the remote, the `homeassistant-off` render scene, a doorbell ring, lamp control.

Findings:

- Off, the weather card's hourly strip drew as a black box without icons, in two shots 30 s apart (`off-home-awake.png`, `off-home-awake2.png`: 94 % of the strip black); on again it drew normally. Fixed in ce38b9c6 (above).
- The bell's alert badge (1 in `on-home.png`) was not drawn after On again, though the topic holds the alert. Fixed in ce38b9c6.
- The `helper.json: onhome.enabled is ignored` warning never reaches the log: `log::log` drops lines before `log::init`, and `Config::load` runs first (`cli.rs`). The Cameras keys' warning is lost the same way. Fixed in a6c0acf9: records sent before the service's own log collector runs are dropped too, so the lines are said once `Service::start` returns.

## Cameras plugin ends its idle feeder when switched off 2026-11-06 (main 099bfc7e)

Helper-only install from 099bfc7e at 13:59 EST, staged in the app's `payload/helper/` with `lumatv helper stop` and `start`: helper sha256 `f0413e041641d3e03c3db7e9650b183b813c5fba81fc76f5a83cd6426b2f48cd` (was `604f071c`). Receipts: `/data/home/tmp/lumatv-plugin-cameras-20261106/` (`feeder-off.txt`, `session.log` from 13:59).

A camera-103 test pop-up left the idle feeder (pid 15291). The switch off was answered 0.03 s after it was sent, and the feeder was gone 0.03 s after that, at the first look (uptime 21140.30 to 21140.36); it used to stay for `feederIdleSeconds` (120 s). Switched on again: ready with 10 cameras. Left in Active Standby with Home in front, the plugin on, helper.json and the theme files as found, the receiver off at -42.0 dB and unmuted (muted through HA while the panel was on).

## Cameras plugin 2026-11-06 (main 4f965451)

Installed 13:35 EST from 4f965451 (origin and forge main) by the standard path: the bundle with cutover `disable`, `install`, `probe`, `enable`, the helper staged in the app's `payload/helper/` and `lumatv helper start`; `tools/lumatv` unchanged (`0473b152`). Installed sha256: compositor `0dff2ac17f1f4722211fd718c845efbf91cbad23557b191a5aedcf40bfcbb70f`, ui `c9628a95420670db2eb9b0b8fede2a2a7b2eec4a24fcc4901abaf227f979ce93`, sm `65f6ca69eb6da66cbfb139817803d0c1e01b03931fe373894b123c3f64df13da` (unchanged), helper `604f071cacd09d597e14b5adff6fb327d8bfae86742d20240d20e52b4dfd7ac5`. Replaced: compositor `3dd284cf`, ui `ba13803e`, helper `77544f13`. Receipts: `/data/home/tmp/lumatv-plugin-cameras-20261106/`.

- Migration: the first start approved `scrypted-cameras` in `plugins/enabled.json` and wrote `scrypted/plugin-migrated`; `link.json` and `settings/scrypted-cameras.json` are unchanged.
- On: the status bar's camera button and the Smart home card's two camera tiles show. A test pop-up of camera 103 was granted the main window at 1348,145 520x292 (15.1 a second); its stream was silent for 2 s and was dialled again (first picture at 3754 ms, 0 lost). The full view of camera 88, opened with `ctl shell show cameras`, was granted the main window (26.2 a second, 0 lost).
- Off through the Settings page's route: the button and the tiles are gone, `GET /v1/cameras` says `off`, the test event answers 409, the bridge's events stop and no connection to it is left. The feeder kept for the next session ends only when `feederIdleSeconds` (120 s) runs out.
- On again: ready with 10 cameras, the button and both tiles are back, and a 103 pop-up played on the main window (15.2 a second). An event that came while LumaTV's saver was up was kept out by the saver's rules (`saver::route_camera`); the route still answers `popup: true`.
- Left in Active Standby with Home in front, the plugin on, helper.json and the theme files byte-identical to before, the receiver off with its main zone at -42.0 dB and unmuted as found (muted through HA while the panel was on). HEOS has reported level 0 since that mute; the main zone's own status page is the reading to trust.
- Untested: the camera button and the Settings switch pressed with the remote, a Cameras card on Home (the layout has none), Ring's doorbell event, the `cameras-off` render scene.

## Backyard's silent starts and the first pop-up after a helper restart 2026-11-06 (main 0e9ee7bc)

Helper-only install from 0e9ee7bc at 09:18 EST: helper sha256 `77544f131ed8e3cf26b222637539b60b80e4485ae4d0731ae3265120c69e42ba` (was `087d4ece`). Receipts: `/data/home/tmp/lumatv-camplane-20261106/` (`session.log` from 09:18, `logs-followup-0918-0941.txt`).

- A live stream with no data 2 s after its PLAY, before any picture, is dialled once more; the reader is shared by the plane and the texture, so the silence is not the plane's. Backyard stays on the main window.
- Camera 88 on the set: full view on a claimed main window 10 of 10 (first picture 151 to 164 ms, 10.3 to 13.8 a second); texture 10 of 10 (178 to 330 ms, 10.0 to 13.5); shell pop-ups on the main window 10 of 10 (151 to 190 ms, 10.1 to 13.1). No start went silent in this run, so the redial is proved by its host test only.
- The 08:56 pop-up with no claim: pop-up ids restarted at 1 with the helper, and the shell, which outlived it, had shown a pop-up 3 before. Ids now start at the helper's start time; the first pop-up after this install showed and played.
- A live start with no window claim has its feeder closed by the compositor ("no claim was granted for it"): TV checks claim with `vwin claim` first.
- Left in Active Standby, helper.json as found (test events off).

## Sizeless cameras' pop-ups on the main window 2026-11-06 (main 87d83650)

Helper-only install from 87d83650 at 08:55 EST by the standard helper start: helper sha256 `087d4ece8998b98d2604790e9a6eff539c7c7ac1f0921e87da6788a0f5dc0ec5` (was `0000c475`), compositor, ui and sm unchanged. Receipts: `/data/home/tmp/lumatv-camplane-20261106/` (`session.log`, `event-popup-*`, `logs-popup-*`, `full-*`, `popup-88-retry.png`).

- The helper read both sizeless streams at its start (88: h265 768x432, 168: h264 640x360) and the cameras topic says `popupVideo: window` for 88, 103 and 168, `stills` for 196.
- Test pop-ups on Home, each granted the main window at 1348,145 520x292: 88 at 11.0 and 11.4 pictures a second (first after 153 ms), 168 at 11.4 (208 ms), 103 at 15.0 (2.18 s). The panel stayed at 119.5 to 120.2 Hz; the compositor flipped 10 to 17 times a second during each.
- Full view on the main window, 88's light stream: 8 of 10 starts at 11.3 to 13.8 pictures a second; in 2 the stream sent no data for 8 s after it opened ("went quiet"), so the decoder never had a picture. The H.265 decoder is not the limit.
- The first test pop-up of 88 (08:56, Home on the profile picker after the saver) was posted but the shell made no window claim and no live session started; the two after it played. Not explained.
- Left in Active Standby, helper.json as found (test events off).

## Camera pop-ups over Home, the UI engine's memory at a restart 2026-11-06 (night, main 75acf6f9)

Installed by the standard path from b6a00593 at 00:14 EST: compositor `3dd284cf`, ui `ba13803e`, sm `65f6ca69` (unchanged); the helper from 75acf6f9 at 00:30, `46895c9c`. Full sha256s in `session.log` of the receipts, `/data/home/tmp/lumatv-idlefollowups-20261106/` (`idle-post-*`, `event-post-*`, `mem-*`).

- Pop-ups over Home claim the main window. Camera 103: granted it, h264 640x480, first picture after 1.06 s, 15.1 pictures a second, the panel at 120 Hz; LumaTV took 15 to 17 % of a core during the 12 s pop-up against 11.9 % before, back within 1 % at +29.9 s. Cameras 88 and 168 list no stream size: with the size read from the stream (b6a00593) they went to the main window, where 88's H.265 stream showed no picture in 8 s and 168's four in 11 s, so 75acf6f9 takes that out and they stay textures. Camera 196 (battery) shows stills.
- Glass at rest on one build, 60 s with no other client drawing: Liquid 10.2 % of a core (16.4 flips a second), Glazed 9.8 % (14.1), Frosted 9.6 % (15.5). WidgetsBisect's Glazed window (11.1 %, 18.8 flips) had a camera pop-up drawn as a texture in it: the feeder at 4.8 % and 253 client commits. `tv-idle-probe.py` fails such a window now.
- A toast on a rested Home is back within 1 % of the 12.3 % before at +24.9 s, the time it shows; nothing stays after it.
- Each UI client restart left 63 MB of GPU memory in the compositor (f802ddd2: VmRSS 265 to 333 MB, Mali native 186 to 248 MB). The engine now gives back 31 to 47 MB at each restart: after three, VmRSS 164 to 173 MB and Mali native 94 to 95 MB (193 and 116 MB fresh). Each start removes about 70 files the client before left in `/tmp/xdg/ui-shm` (580 files, 63 MB after a day). The compositor wakes 253 to 287 times a second at rest, its loop about 55 of them, the rest Mali's GPU threads.
- Left in Active Standby with the theme files byte-identical (cardGlass Liquid, as found at 23:28), pop-ups on, helper.json as found, the receiver unmuted at 38.0.
- Untested: a real camera event over an app; a pop-up of camera 88 or 168 on the texture path with this build.

## HDMI 2's audio decoder after a compositor restart, 2026-11-05 (night, main 7575e89b)

Done 22:53-22:58 in the volume bar session below, the TV woken from standby for it: after the compositor restart `lumatv inputs status` held no port with no input app running, and a Marquee film played. The receiver was on at 38.0 after the wake and went to standby with the set at the end.

`tools/lumatv` `03ddc6a0` installed 22:35 EST (replaced `56899321`); no restart, nothing launched. Receipts: `/data/home/tmp/lumatv-hdmi2dec-20261105/`.

Cause, from SAM's log and LG's CEC log: `cutover disable` restarted to LG's compositor without ending the input apps, so HDMI 2 in the background died with it (exit 11 at 21:35:40 and 21:43:21) and left `HDMI_PORT2` open. `inputs release` then launched HDMI 2, whose CEC Set Stream Path woke the Apple TV; it answered Active Source and `com.webos.service.eim` launched HDMI 2 again 5.5-5.8 s after the release closed it (21:36:50, 21:44:30). Every restart now ends the input apps first, and `inputs release` is removed; install scripts drop that step.

## Volume bar holds its number after a held key 2026-11-05 (night, main f802ddd2, installed 22:53)

Recorded on the set at 22:06 with ed45a97c installed, nothing installed or restarted, over Marquee's menu with no media playing: four 1 s holds (repeats every 100 and 40 ms) and six taps, with the keys, the bar's `ctl shell` level, the helper's posts and MV commands (strace of the helper) and the `receiver` topic on one clock. The receiver was put back to 39.5, unmuted, as found. Receipts: `/data/home/tmp/lumatv-denonvolume-20261105/` (`rec1/timeline.txt`).

- Cause: LG's audio service passes every volume key on to the Denon over CEC too. The helper had the bar's level 8 to 11 ms after the key and the receiver reported it about 40 ms later, but the Denon took the key's own CEC step 120 to 300 ms after the key, usually after that report. The bar gave up its target at the first report of it after the 200 ms hold gap, so three of the four holds then showed the late step and the helper's read-back correction 400 ms after its last command: 36 then 36.5 after a hold down, 40 then 39.5 after a hold up, 35.5 then 36. Each tap overshot one step until that read-back, which could resend a level the bar had already moved past. The first press after 6 s without a change was not counted (the bar's copy of the topic had aged), so only its CEC step moved the receiver.
- f802ddd2: the bar keeps the target until the receiver has reported it after the last post with nothing else for 500 ms, or 1.5 s after the last key; the helper hears every reading, sends the level back when a step moves the receiver after it got there once no level has been asked for 400 ms (within 1.5 s, at most 3 times), resends a failed command and always sends the newest level; a key on an aged copy counts and goes out when the newest copy confirms it. Host replays of the recording: `rustui/ui/src/system/volume.rs` (the four holds: none steps back now, each ends on the receiver's level) and `helper/app/src/receiver_volume.rs` (the hold up: one correction at 1309 ms, none while the keys come).
- Installed 22:53 EST from f802ddd2 (origin and forge main; 55de44be adds only docs and `tools/volume_check.py`) by the standard path, the set woken from standby once LG's panel refresh had run (run 621 to 622): the bundle with cutover `disable`, `install`, `probe`, `enable`, the helper staged in the app's `payload/helper/` and `lumatv helper start`. Installed sha256: compositor `f9e65297a89a27fd9c25f96de21857ed13d7d45d4b47cead3b6910be21447cf3`, ui `3df65190f8c9bfb0917bcae950f87d13de2d120c5a1bed37e074158075100eb4`, sm `65f6ca69` (unchanged), helper `758ce955cdf1d47a42ec68e052a6095c5a0f38881c51e145a4e65371747681ba`, `tools/lumatv` `03ddc6a0` (unchanged). Replaced: compositor `c676f650`, ui `67a45a21`, helper `cbd18df8` (kept in the receipts' `backup/`).
- Checks, `tools/volume_check.py` over Home with nothing playing, receiver 38.0 unmuted (cap 41.0), keys on the SSAP key device: 10 of 10 holds pass (after each release the number did not move, it equalled the receiver's level and no target was left); a change made at the receiver showed 4 of 4 times, 44 to 107 ms after it; on taps the receiver's CEC overshoot (36.0 between two reports of 36.5) never showed and the helper put it back 0.47 s after the key. Key to the bar's new number (`ctl shell` read every 4 to 10 ms): median 12.6 ms, 18 of 20 under 20 ms. The first press, 18 s after the helper's restart, took 135 ms: the bar's copy of the topic had aged, so it counted the key at once but showed it only with the receiver's next report (116 ms after the key); one tap took 141 ms with no report in between (not traced). Receiver back at 38.0 unmuted. Receipts: `vc/summary.json`.
- After the restart: `lumatv inputs status` held "" with no input app running, before and after the film; Marquee resumed Memento (a `media` pipeline with the audio and video decoders, the picture captured at +5 s) with the receiver at 28.0 for 23 s, Back stopped it, the receiver went back to 38.0. Left in Active Standby with Marquee in front.
- Untested: the real remote (the keys came through the SSAP key device), holds longer than a second, a muted receiver.

## Glazed glass at 120 Hz, the calm commit hold back 2026-11-05 (night, main ed45a97c)

Installed 21:44 EST from ed45a97c (origin and forge main) by the standard path: the compositor bundle only, `lumatv inputs release` after the compositor restart (released: true). Installed sha256: compositor `c676f650ea9d7e82b5c87ccb88587ffc55a68b76a57844570537eb7058993ee5`, ui `67a45a21d18b1d36c3dffd0e92190775a42ce3af5411f7baa80b5539d05380f1`, sm `65f6ca69` (unchanged); helper `cbd18df8` and `tools/lumatv` `56899321` untouched. Replaced: compositor `e9b1702d`, ui `7a81895c`. Receipts: `/data/home/tmp/lumatv-widgets-20261105/` (`session.log`, `gate/` with the rings in `gate/rings/`, `idle-wb-*`).

Checks, owner's theme with the Glazed card glass, 120 Hz, 3 cycles each:
- home-widgets 0 dropped and 0 intervals over 20 ms after a frame of a motion (f7226459 under Glazed: 58 and 34; de53f401 under Liquid: 0 and 0); quick 0 and 0 (2 and 2); settings-scroll 2 and 0 (18 and 0), within the re-gate's allowance of 3. The calm commit hold is back and dropped nothing under Glazed.
- Idle Home, 60 s, same build: Glazed compositor 7.65 % and UI 3.46 % of a core (11.11 %, 18.8 flips a second), Liquid 3.84 % and 2.26 % (6.10 %, 13.9 flips a second; the glass switched with `theme set` and the theme files put back byte for byte). Under Glazed the idle frames were mostly the moving wallpaper's steps, each the whole screen with 94 layers, about 10 a second (the ring at 22:05); the backdrops' own time per frame fell from 813 µs (82996a22 under Glazed) to 1 µs.
- The release launched HDMI2, which woke the Apple TV over CEC and came to the front; HDMI2 was closed with `closeByAppId` before the gate and Plex put back in front at the end. A gate run cut off at 21:47 left the pop-ups off, the refresh at 120 and the wallpaper's motion off: all put back, the theme files byte-identical.

## Live TV over the tuner, BER n/a, Hide broken pictures removed 2026-11-05 (night, main 8454edf4)

Installed 21:36 EST from 8454edf4 (origin and forge main) by the standard path, with `lumatv inputs release` after the compositor restart (released: true). Installed sha256: compositor `e9b1702da714e3abcb1a64e77f2416d95a693f7c4f5a16c319b61f476c4682ff`, ui `7a81895c951fab09fb9563f7f34ba5ed7654b7801d0d29537c364954e1ae5c97`, sm `65f6ca69` (unchanged), helper `cbd18df839b26fa5ecdd33982ea186bce0d2ac79b366646dab7f09e1ea4a305e`, `tools/lumatv` `56899321` (unchanged). Replaced: compositor `898ccab5`, ui `8b3eadd7`, helper `2c537463`. Receipts: `/data/home/tmp/lumatv-tuneryield-20261105/`.

Checks:
- The cause, with luna alone and a SCAN pipeline held on 16.1: LG unrealized the pipeline 1.0-1.1 s after Live TV's launch; a `changeChannel` on it then made it `RENDERING` again and Live TV's video never connected (LG's broadcast client left after 419 ms). `stop` and `close`, `close` alone, or leaving the pipeline alone kept Live TV playing.
- Live TV over the meter: PASS on RF 32 (picture) and RF 29 (Live TV up with LG's own "No Signal" at 17.8 dB); the meter read "the TV took the tuner", then "Live TV is in front"; main video connected to Live TV for the 12.5 s watched.
- Live TV over a stream of 2.1: PASS, picture within 2.3 s of the launch and for the 14 s watched; the stream ended with "The TV is using its tuner" and `Preempted("Live TV is in front")`.
- Plex on 2.1 through this helper: 42 segments in 45 s, the first at 3.1 s, the programme 1.0 s after the request.
- Hide broken pictures through Plex on 16.1, a Plex session per run: off and on 52 segments each with identical output, as 16.1's tables never came (31-255 packet errors) and every other RF channel read none; the earlier 0 segments with it on came from one Plex session id reused across runs. Removed.
- The meter on RF 29 shows `BER n/a` for LG's full count; the page has no Hide broken pictures row.
- After the release `com.webos.app.hdmi2` came back in the background and holds `HDMI_PORT2` (as it did before the install).
- Untested: Live TV over a reception check, and Live TV opened with the panel off.

## TV session 2026-11-05 (night, main 65df7ada: screensaver)

Installed 21:00 EST through `tv-first-light.sh deploy` and cutover `disable`, `install`, `probe`, `enable`. Installed sha256: compositor `898ccab5a1bfa855cf86aba826bd44823789082f288362f9ec58448e56961a84`, ui `8b3eadd74eb437e6c91ff3fbc22db8f9de648334b510ab11d48fbbfd4cfabe83`, sm `65f6ca69` (unchanged); helper and `tools/lumatv` untouched. Receipts: `/data/home/tmp/lumatv-saver-veto-20261105/`.

Checks:
- tvpower's request (`power2/turnOnScreenSaver` by hand) over Marquee playing a letterboxed film (1920x818 at y 131): both lists asked, LumaTV answered no, power state stayed `Active`, LG's saver app not launched, nothing drawn. Over Marquee's Home with no video: LumaTV's clock up, Up ended it.
- LG's screen manager now receives Marquee's video window (`fullScreen: false`); it still does not hold the screen-saver timer back for it (165 to 115 s with no key), so outside LumaTV LG's saver still starts over a letterboxed Marquee film unless Marquee answers tvpower itself.
- Each compositor restart left `HDMI_PORT2`'s audio decoder held and Marquee's playback failed ("could not start the video stream") until `lumatv inputs release`.
- Untested: the real 3-minute idle timer running out (only the hand-made request), the hold-Home escape restoring LG's saver (tvpower was seen dropping a client whose connection ended).

## TV session 2026-11-04 (main 0c1d3ae5)

Installed 08:32 EST with `compositor/tools/build-tv.sh`, `tv-first-light.sh deploy` and cutover `disable`, `install`, `probe`, `enable`; `tools/lumatv` and the helper went in as copied files (`lumatv helper start` swaps the helper). `install.py` and `tv-install.sh` (`/data/home/tmp/lumatv-install/`) are stale: they run `lumatv apply`, which no longer exists, and `cutover install` without `disable`; the set's app directory already equalled the 0c1d3ae5 package apart from those two files. Boot-direct stays off (`flag false, api true`).

Installed sha256: compositor `d79501e9fe07631e2ad9c263804a3e07941152d7d28e132d0d73ef1a48e975b0`, ui `03a019d511d9fb7d68360dfff36b5d10ea9bc954da03d82baf21291ffe07d2e7`, sm `f9625a8a57d9a226647c94065cc06c4ee11072bbd428935e6ba01cc0c7b3134d` (unchanged), helper `ab4bd984998717530811a9210b50e2e614961d427a725181d6fb4956b85e7610`, `tools/lumatv` `d95b6fe7474bab00aaddee53bb71a269a8dd34e552d005e4d793f3694d9b6c9c`. Replaced: compositor `bc5a069b`, ui `0a8467e6`, helper `94ebaded`, `tools/lumatv` `bc28257a`. Receipts, backups and the installed binaries: `/data/home/tmp/lumatv-tv-20261104/` (`results.json` lists every receipt path). The staging worktree `/tmp/lumatv-r28` (target of `/data/home/tmp/lumatv-next`) is at 0c1d3ae5 with its build. End state: TV on, LumaTV's compositor live and persistent, failures 0.

Checks, with keys injected through `ctl remote` (the real remote and the wheel were not used):
- Install health PASS. Keymap PASS: Live TV logged 18874401 and 18874402 for CH+ and CH-, Back 18874371 and the digits; OK, Back and arrows worked in Marquee, YouTube and Netflix. Back-to-Home PASS with Homebrew Channel and Punktfunk. Live TV banner PASS: LumaTV's only, gone after 5 s, INFO card and a second INFO ends it.
- Channel guide FAIL. `ctl shell show guide`, OK, Back and CH± after it work, but the Guide key opens LG's guide: `com.webos.app.livemenu` is an Overlay window and the `foreground` topic reports only the card (`input.rs` `foreground_app`, `guide/host.rs` `update`), so the guide's trigger never fires. LG's guide needs another trigger (the overlay in the topic, or the key).
- Smart home card: focus look PASS in both looks. Lamp control is off in the helper (`controllable 0`), so OK on a lamp opens its item menu and sends nothing. No sensors are shared (sensor sheet untested). The card scrolls both ways on `ctl wheel`.
- Weather card PASS on an overcast sky at 120 Hz: 120 fps, worst interval 8.4 ms, 0 dropped. Storm and snow moments untested.
- Cameras PASS: grid, Front Door full view with the blurred fill, Downstairs Door note with Try again and the helper's reason line. Offline retry untested (all cameras online).
- 120 Hz gate (home-idle, home-dpad, quick, settings-scroll, home-widgets) FAIL: panel 119.9 Hz and 0 dropped frames everywhere, but the first frame after a key took 69-81 ms (quick 819 ms, OSD off at the key) against a 50 ms limit, and home-dpad, quick and home-widgets had 1, 1 and 4 intervals over 20 ms. The 30 Oct run had first frames of 1.2-9.8 ms. Explained: not a latency. lginput2 made the SSAP key device (`event10`) and `event12` anew at the 08:50 wake, the compositor had read only the devices found at its start, so the gate's keys never arrived; the idle timer ran out at 09:05:57 (`ctl keys` counted 250 keys for the session, the panel dim from 09:06:15 lasted until the owner's Power key at 09:17:12) and LumaTV's saver was up, drawing its second hand every 100 ms. The "first frame" was the wait for the next sweep, uniform over 0-100 ms. Fixed on main (the compositor opens devices made after its start; the gate refuses to run when the compositor has not opened the key device). The numbers need a new run on the fixed build.
- Untested: real CH+ and CH- keys, the Magic Remote wheel direction, LG's banner returning when the UI ends, the sensor sheet, the storm moment, the offline retry.

## TV session 2026-11-04 (afternoon, main 2f2559c1)

Installed 14:54 EST with the set in standby (the panel stayed dark until the 14:59 wake) through `compositor/tools/build-tv.sh`, `tv-first-light.sh deploy` and cutover `disable`, `install`, `probe`, `enable`; no reboot, boot-direct off. `tools/lumatv` (hash equal to the morning's) and the helper (sources unchanged since 0c1d3ae5) were not replaced. A helper built in another checkout is not byte-identical (`6b2eb3e2`, 8979832 bytes, against `ab4bd984`, 8985136) because the layout follows the checkout path, so a same-source rebuild is no reason to swap it. `tools/build-ipk.sh` needs the staging tree's capture, jpeg, vplane, gfn and card builds and does not run in a fresh worktree.

Installed sha256: compositor `01c79f54ffa16bf087a410ffef27997c79411c5b47ea499662c49e084a08388f`, ui `ff561261e170cbfa63b5db3377717e97513a1749f83b89c8fdd268ea5f170f55`, sm `f9625a8a57d9a226647c94065cc06c4ee11072bbd428935e6ba01cc0c7b3134d` (unchanged), helper `ab4bd984998717530811a9210b50e2e614961d427a725181d6fb4956b85e7610` (unchanged), `tools/lumatv` `d95b6fe7474bab00aaddee53bb71a269a8dd34e552d005e4d793f3694d9b6c9c` (unchanged). Replaced: compositor `d79501e9`, ui `03a019d5`. Receipts, backups, binaries and the deployed bundle: `/data/home/tmp/lumatv-tv-20261104b/` (`results.json` lists every receipt path). End state: TV on at Home on Nitin's profile (Isabel's was active at the start; Nitin switched at 15:02 and stayed), compositor live and persistent with failures 0, boot-direct off, refresh policy auto, camera pop-ups on, theme as found.

Checks (keys injected into the SSAP key device by `kb.py`; Nitin used the real remote for the physical steps):
- Install health PASS. Input hotplug PASS: the compositor opened `event1` (Smart Remote RCU Input) and `event12` (LGE Network Input), which the old build never had, and watches `/dev/input`; a Bluetooth controller's nodes (`event8` to `event10`) that came back at each wake were noticed within 3 s and left alone. lginput2 did not re-create its own devices at either wake, so a uinput node (`/tmp/lumatv/uinput-key.py`) stood in: opened in 1.6 s, its keys delivered, made anew a second time and opened again. Not repeated: the real remote right after the 15:08 wake.
- Guide PASS on every route. The Guide key (injected, and Nitin's real one) opens LumaTV's guide and Live TV sees no key. LIST and the banner's Guide button go through SAM: the journal has `LG's guide launched (SAM launched it)`, `closeByAppId` answered and `window N of LG's guide is mapped and is not drawn`, and no capture shows LG's guide. OK tunes (5-4 to 2-2) and closes it, Back closes it without Live TV seeing the key, CH+ works after (2-2 to 2-3). The layout of 2f2559c1 reads clean on the set: the now-dot shows under the ruler, titles are whole or absent, no line runs through a word, the sheet hides the page.
- Camera labels in the light look PASS: each label sits on a visible plate and reads over the foliage.
- Ring downstairs door FAIL against "2 to 5 s": the bridge answers in 3.5 s every time; the first start played at 10.9 s (7.4 s after the bridge, 24.2 fps for 37 s, 0 lost), the next two (a fresh open, then Try again) got "Scrypted sent no picture in time" after 8.5 s. The grid tile showed "No picture" and then Scrypted's own "Snapshot Timed Out" picture.
- 120 Hz gate FAIL: its key-device check passed, but the TV re-timed the panel to 100 Hz (10.00 ms, at about 15:17 and again at the gate's start) and kept it: 99.9 Hz on every surface against 119.9 this morning. First frame after a key: home-dpad 928 ms, quick 1323 ms (no burst), settings-scroll 474 ms, home-widgets 9.0 ms (limit 50; 30 Oct 7.6, 9.8, 1.2 and 8.0), with the OSD off at the key on the three slow ones. Compositor-counted drops: 6, 14, 3, 17 and 13 over home-idle, home-dpad, quick, settings-scroll and home-widgets. The causes are below. The gate also writes `"weather.animated": true` into theme.json when it puts the setting back, so the file stops being byte-identical; restored by hand.
- Open on Live TV: LG's own Guide button on the launch banner stays drawn. The claim covers the bar only (`x 0, y 556, w 1506, h 168`; `option.bannerPosition` is `none`) and the button (x 27-251, y 743-796) lies below it, drawn by Live TV's own surface (`ctl windows` lists no other window). LumaTV's banner (x 64-1518, y 870-1023) lets the picture show through its plate.
- Untested: the real remote right after the second wake, a doorbell start while the doorbell is awake.

### Causes of the afternoon's 120 Hz gate failure

- The panel ran at 99.9 Hz because the Ring doorbell's full view (a 25 fps stream in the main window) made the TV re-time it at 15:17:16; the compositor's log has `the panel refreshes every 10.00 ms now (8.33 before)`. Only a 30 or 60 fps video restores 120 Hz (`docs/research/vwin-refresh-result.md`). `gate.sh refresh 120` printed `DE2VSYNC/s 100.1` and the gate ran on; it now measures the panel first and stops.
- The OSD was not off. In each of the 26 captures (of 41) that lost CPU 0's head, CPU 0 has no event of any kind (timer, USB, network, scheduler, OSD) from the capture's start until the OSD interrupt appears, while CPUs 1 to 3 are normal, and the dump's header counts lost events (`entries-in-buffer/entries-written` 498175/550637 for quick-m0-r2): the ring overran on CPU 0, which takes every device interrupt, at 20.8k to 33k events a second (11.4k on 30 Oct). The load is a USB game-controller dongle polled at 1 kHz (`ohci_hcd:usb8` 1000/s against 62), `eth0` 550/s (95) and `ipc_vdec` 330/s (0). The compositor's own flip ring shows a flip every 10 ms through the same stretch and the first flip 32 ms after the quick key; key to first flip over 51 open windows is median 16 ms and p90 28 (30 Oct: 12 and 22 over 72). On the idle set `osd_irq` ran at 99.9/s for 150 s with no gap over 80 ms, `lg1k-fb` cannot runtime-suspend (`power/control` is `on`) and all five PQE-PM clients are active. This morning's 120 Hz run shows the same (17 of 36 captures), 30 Oct 9 of 129, and so does round 11's Dolby Vision finding.
- The compositor's two-second look at `/dev/input` (9527ab15, installed 14:54) held its loop for 115 to 178 ms in every capture, against 0 or 1 on 30 Oct and this morning; these are the 6 to 17 drops a surface. The look now skips nodes with no device behind them and nodes already judged.
- The run took 1387 s against 873 because LumaTV's own GPU jobs counted as an app's drawing and every capture of a key was repeated twice.
- Open: Home is not at rest. Idle flips a second before the first key: 2 on 30 Oct, 14 on Isabel's profile this morning (`bc5a069b`), 96 on Nitin's profile (`2f2559c1`); empty frames (`owed 0 px`), the UI engine asking for every refresh, the compositor at 17 % and the UI at 15 % of a core on an idle set. Which animation of the Smart home, weather or camera cards holds it is not found.
- Untested on the set: the input fix (host tests only), the 16 MB capture ring's memory (32 MB more while a capture runs; 643 MB was available), the gate's new checks in a real run.
- To re-measure: play a 30 or 60 fps video for a few seconds with no camera pop-up open, `gate.sh refresh 120` and check `DE2VSYNC/s` is near 120, install the build from main, run the 120 Hz gate. Expected: no `warn loop: 1xx ms in one pass` every 2.0 s in `ctl ring`, `trace_complete` passing, key to first flip 10 to 30 ms.

## TV session 2026-11-04 (evening, main 749156b0)

Installed 17:10 EST with the panel on at Home (Nitin's profile) through `compositor/tools/build-tv.sh`, `tv-first-light.sh deploy` and cutover `disable`, `install`, `probe`, `enable`; no reboot, boot-direct off. `tools/lumatv` and the helper (sources unchanged since 2f2559c1) were not replaced.

Installed sha256: compositor `51858d6422f28ad3be3735592ba6ed7e8bc19bf94a519814f999e06917000a55`, ui `3834e7743f4e6419291ee80cf47adfa0f06ce2f08f67117e223d5a37d4228ff2`, sm `f9625a8a57d9a226647c94065cc06c4ee11072bbd428935e6ba01cc0c7b3134d` (unchanged), helper `ab4bd984998717530811a9210b50e2e614961d427a725181d6fb4956b85e7610` (unchanged), `tools/lumatv` `d95b6fe7474bab00aaddee53bb71a269a8dd34e552d005e4d793f3694d9b6c9c` (unchanged). Replaced: compositor `01c79f54`, ui `ff561261`. Receipts, backups, binaries and the deployed bundle: `/data/home/tmp/lumatv-tv-20261104c/` (`results.json` lists every receipt path). End state: TV on at Home on Nitin's profile, compositor live and persistent with failures 0, boot-direct off, refresh auto, pop-ups on, theme files byte-identical to the start.

Checks (keys injected into the SSAP key device; Nitin could not get to the TV):
- Install health PASS: live, mounted, persistent, failures 0, native Home visible. `check-boot.py --now` still ends FAIL on its boot-line criterion alone (the 10:52 boot is older than the RAM log; no reboot).
- Input look (67ecf63c) PASS: no `warn loop` line in 178 s at rest (2f2559c1: one of 122 to 143 ms about every 2 s). Since the install 17 loop warnings of 8 to 17 ms, none periodic (the gate's captures, a Home key, the switcher opening). The compositor holds event0 to 7, 11 and 12 open as before; one kb.py Up raised `ctl keys` delivered from 2880 to 2882; a uinput node made twice was opened as event14 within 2 s and its Right and Left were delivered.
- Slim banner (413c7e85) and Guide-chip mask (8d865013) PASS on a Live TV launch at 1.5, 2.9, 5.0 and 5.6 s: no LG Guide button (the mask claims the bar and a 237 by 66 chip at 21, 737), the strip centred with its foot at about y 890 and gone at 8 s, its plate opaque (two different pictures differ by at most 3 levels inside it). CH+ puts the new channel in the strip in 0.4 s, INFO opens the expanded card, Back removes it.
- Idle Home, read-only, Nitin's profile, without IdleHome's fix: at 120 Hz with the screensaver off (60 s, no key) 119.9 flips a second, every flip animating, 0 empty frames, the compositor at 30 % and the UI at 75 % of one core; at 100 Hz with the screensaver up 99.9 flips, 33 % and 75 %. `ctl` has no Demand field; the count of animating flips stands for it.
- 120 Hz gate, provisional (the idle fix is not installed): five surfaces, 3 cycles, 17:39 to 17:58, panel 119.9 Hz in every window, every trace complete, log errors 0, p90 render 1.6 to 2.8 ms. First frame after a key: home-dpad 5.6, quick 2.5, settings-scroll 4.8, home-widgets 7.5 ms (limit 50; afternoon 928, 1323, 474, 9.0). Compositor drops over home-idle, home-dpad, quick, settings-scroll, home-widgets: 0, 3, 3, 9, 8 (limit 0; afternoon 6, 14, 3, 17, 13). `burst_over20` 3, 13, 10, 10 on the four keyed surfaces (limit 0; afternoon 0, 1, 0, 1), and quick's burst ends 1795 ms after the key (limit 180). Only home-idle passes.
- Untested: the real remote (the three physical steps), OK pressed 7 s after a launch (LG's banner with its chip), the strip over a bright ad and in the light look, a device made anew by lginput2 at a real wake, the Ring.

Findings:
- The panel stayed at 100 Hz after the afternoon's Ring test until a Live TV launch at 17:25 brought it to 120.5 Hz; gate.py's panel check passes only after such a video.
- Back on Home with an app held opens the app switcher for 45 s; Up is a harmless key to end the screensaver.
- The install regenerates `/var/lib/lumatv/theme/Tokens.js` (accent `#A79BF5` becomes `#9898E1` from the same theme.json); restored to the bytes found. The gate still rewrites theme.json and the profiles index while it runs; restored byte-identical.
- gate.py needs 3 cycles or more and five surfaces take 19 minutes. The compositor's startup `info trace:` lines fill the 512 KB RAM log in about 4 minutes.

## TV session 2026-11-04 (night, main f98fb940)

Installed 19:25 EST with the panel on at Home (Nitin's profile) through `compositor/tools/build-tv.sh`, `tv-first-light.sh deploy` and cutover `disable`, `install`, `probe`, `enable`; no reboot, boot-direct off. The helper (clippy-only source changes since 749156b0) went in as a copied file followed by `lumatv helper start`; `tools/lumatv` (unchanged) was not replaced. Main's b876d523 (Settings switches) came after the build and is not installed.

Installed sha256: compositor `90f02541def04d054ab9326d49245d88bd25531a274890c0714597b32436a6c6`, ui `a34981996fa8e6a2cbfdfd7766704b6533e5c4cff171f9558897ec55fe6fbf3a`, sm `f9625a8a57d9a226647c94065cc06c4ee11072bbd428935e6ba01cc0c7b3134d` (unchanged), helper `48d10c50fcede369eadd39e506f346389536964b9dd09863e925619abece5e68` (built in `/data/home/wt-tv4`; the layout follows the checkout path), `tools/lumatv` `d95b6fe7474bab00aaddee53bb71a269a8dd34e552d005e4d793f3694d9b6c9c` (unchanged). Replaced: compositor `51858d64`, ui `3834e774`, helper `ab4bd984`. Receipts, backups, binaries and the deployed bundle: `/data/home/tmp/lumatv-tv-20261104d/` (`results.json` lists every receipt path). End state: TV on at Home on Nitin's profile, compositor live and persistent with failures 0, boot-direct off, refresh auto at 120 Hz, pop-ups on, theme files byte-identical to those found, lease released.

Checks:
- Install health PASS: live, mounted, persistent, failures 0, helper answering, native Home visible. `check-boot.py --now` still ends FAIL on its boot-line criterion alone (no reboot).
- Idle Home, Nitin's profile, screensaver off, 60 s without a key, the sky moving as Nitin chose: 119.9 flips a second, every one animating, UI frames 119.9 a second with 0 empty; compositor 24.8 % and UI 6.8 % of one core (749156b0: 30.2 % and 74.8 %). With the sky switched off in the theme, as the gate does for its still surfaces: 8.5 flips a second, none animating; UI frames 8.5 a second, 4.5 of them empty; compositor 3.1 % and UI 1.9 %.
- 120 Hz gate, five surfaces, 3 cycles, 19:33 to 19:50: panel 119.9 Hz in every window, every trace complete, log errors 0, p90 render 2.1 to 2.6 ms. First frame after a key: home-dpad 10.2, quick 8.0, settings-scroll 7.7, home-widgets 4.4 ms (limit 50; 749156b0: 5.6, 2.5, 4.8, 7.5; later now because Home no longer flips at every refresh, so a key waits for the next tick). Compositor drops over home-idle, home-dpad, quick, settings-scroll, home-widgets: 0, 1, 1, 10, 7 (749156b0: 0, 3, 3, 9, 8; limit 0). `burst_over20` on the four keyed surfaces: 0, 1, 16, 7 (749156b0: 3, 13, 10, 10), and quick's burst ends 132 ms after the key (749156b0: 1795; limit 180). Home-idle and quick's burst end pass; the rest still fail. The idle fix explains quick's burst tail and most of home-dpad's and quick's drops; settings-scroll and home-widgets did not change. Their late flips sit at the same moments of every window (settings-scroll at 0.07, 3.5 and 5.9 s with the compositor's pass at 9 to 12.6 ms against the 8.33 ms refresh; home-widgets at 4.4 to 5.9 s), so they come from those surfaces' own frames.
- 120 Hz restore (7e9982f5) FAIL: after the Ring's full view re-timed the panel to 100 Hz (`kms: the panel refreshes every 10.00 ms now`, 3.8 s after OK) and Back closed it, the panel stayed at 99.5 to 100.8 Hz with `connect_src=NONE`; no `the panel refreshes every 8.33 ms now` line, osd_irq about 100 a second. The compositor's request did go out, but 121.5 s after Back (see the findings), and the firmware ignored it.
- Nitin on the real remote: Home feels instant; Live TV shows the new bar with no grey Guide button (`shots/N-livetv-a.png`, `N-livetv-b.png`); the Info, Back, Home sequence ran (Home in front again at 19:33:09), no verdict reported for it.
- Boot direct was not turned on: Nitin decided at 19:40 that the design changes first (no 5 s hold). The flag is off.

Findings:
- Closing the Ring's full view leaves the cameras app's hidden VideoWindow (`org.nphil.lumatv.cameras`, 16 by 16, not exposed) in the scene for 120 s. `panel_rate_clear` counts any VideoWindow, so `refresh: the panel was left at 100 Hz by a video; 120 Hz asked for, no video window left` came at +121.5 s, not +1.5 s.
- That request is ignored with no source connected: 16 s later the panel was still at 100 Hz. The helper's own `1 60` write during the view (`frame rate: wrote 1 60 to fr_rate ... the output measures 99.9 Hz`) was ignored too. A Live TV launch (59.94 fps) put the panel back at 120.0 Hz.
- The Ring's stream showed no picture in the first of two tries (`Scrypted sent no picture in time`, 50 s, the panel stayed at 120 Hz) and played in the second.
- Killing the install client between `probe` and `enable` does not stop `cutover enable` on the set; a second `enable` answers "the compositor is already mounted".
- The install regenerates `/var/lib/lumatv/theme/Tokens.js` again (`2a7ffbce` becomes `0d8c012d`); restored to the bytes found. The gate rewrote theme.json and the profiles index again; both restored byte-identical.

## TV session 2026-11-04 (late night, main c7704853)

Installed 21:53 EST with the panel on at Home (Nitin's profile) from c7704853, built in `/data/home/wt-tv5` once the commit was on origin and forge main, through `compositor/tools/build-tv.sh`, `tv-first-light.sh deploy` and cutover `disable`, `install`, `probe`, `enable`; then `tools/lumatv`, `index.html`, `launch.js` and `app.js` as copied files and `lumatv helper start`. The three app files in the repo are templates (`{{displayName}}` and the like); they were rendered the way `tools/build-ipk.sh` does, `appinfo.json` and `style.css` were left alone. `helper.json` had no `frameRate` key before the helper started. Main's later commits (23470fba up to 7c3c8d36) are not installed. This build starts every compositor with the retime clip on (e888426a turns it off by default), so `ctl retime off` was run after each start and it reads off now; any restart before the next install turns it on again.

Installed sha256: compositor `2005f0ad24ae22c0f4c6d624d952599d3a9a8584f6135a0915411fee023fd2d1`, ui `2f4fa0e9e15c0db05662d72a3bf6dca52668355046eb06297b5af5de9a3988bb`, sm `65f6ca69eb6da66cbfb139817803d0c1e01b03931fe373894b123c3f64df13da`, helper `4eaf20b1545861bc83534659defec21701e36fa7138df1652551e972e16289ec` (built in `/data/home/wt-tv5`), `tools/lumatv` `19e131b656e4e07b42faff9394a39195194aee4a6ab71e2e7bbcebe68d16670e`, `index.html` `e180ece6b8f5b7aa38d88de83a40fa4a6e0373ac932ea4a959245bf1c427969b`, `launch.js` `dab85ec16ecdeef476c073ba014117e0e50f5ca27dcd4f6a3be760e301cb030e`, `app.js` `c0e60f5f7d48d46d07fc41be90bc47e490f249f0f743be6ffac0ade6e632cbe4`. Replaced: compositor `90f02541`, ui `a3498199`, sm `f9625a8a`, helper `48d10c50`, `tools/lumatv` `d95b6fe7`, `index.html` `41656e4e`, `app.js` `467de598` (`launch.js` was absent). Receipts, backups, binaries and the deployed bundle: `/data/home/tmp/lumatv-tv-20261104e/` (`results.json` lists every receipt path). End state: TV on at Home on Nitin's profile, compositor live and persistent, failures 0, boot direct on, retime off, lease released.

Checks:
- Install health PASS: live, mounted, persistent, failures 0, helper answering. `check-boot.py --now` ends FAIL on its boot-line criterion alone (no reboot).
- Idle Home, Nitin's profile, saver off, 60 s without a key, the sky moving: 119.88 flips a second, all animating; UI frames 119.9 a second, 0 empty; compositor 25.2 % and UI 7.6 % of one core (f98fb940: 24.8 % and 6.8 %).
- 120 Hz gate, five surfaces, 3 cycles, 22:14: panel 119.9 Hz in every window, every trace complete. home-idle and home-dpad PASS; quick, settings-scroll and home-widgets FAIL (f98fb940: only home-idle passed). First frame after a key on home-dpad, quick, settings-scroll, home-widgets: 4.1, 9.6, 8.3, 6.3 ms (f98fb940: 10.2, 8.0, 7.7, 4.4). Compositor drops over the five surfaces: 0, 0, 0, 6, 4 (f98fb940: 0, 1, 1, 10, 7); `burst_over20` on the four keyed surfaces: 0, 3, 12, 9 (f98fb940: 0, 1, 16, 7); quick's burst ends 176 ms after the key (limit 180; f98fb940: 132).
- Retime FAIL (visible). `tv-retime-probe.py restore --clip25` (a 640x360, 25 fps, 710-byte clip made with ffmpeg) provoked 100 Hz at 22:42:32.9; the panel was back at 120 Hz at 22:42:38.0, 0.4 s after the retime clip began and 2.3 s after the 25 fps claim ended, stayed there, and everything was cleaned up. Nitin saw no blink and no square top left, but the picture left Filmmaker Mode while the black box stood bottom right and came back after it. LG's logs hold no pqcontroller, videooutputd or picture-mode line for 22:42:30 to 22:42:50, and which of the two videos does it is not isolated. The Ring's full view retimed once as well (22:15, back at 120 Hz 2.3 s after Back).
- Saver probes PASS: the ScreenSaver timer is 180 s and its 5 subscriptions answer (T1); the pad, touchpad and smart-remote touchpad nodes are opened "(activity only)" (A); the video saver came up after 181.6 s and a key restored the dim in 0.053 s and removed the saver in 0.062 s (T6); a virtual pad and a mouse removed it in 0.056 and 0.053 s and restarted the timer (B); LG's saver over `org.webosbrew.hbchannel` ended 0.358 s after OK with the app still in front (T3); Power with LG's saver up gave Active Standby 243 ms later and `powerOn` with reason `remoteKey` woke the set to Home (T5). The dim had reached 74 of 75 when T6's key came, so the restore from the ramp's 30 is untested. Receipts `saver/*.json`.
- Nitin on the real remote, 22:57: smart home card, camera button, dock and Settings all OK.
- Boot direct (`bootdirect/`): `lumatv boot-direct on` PASS (flag, stub, sam web, no Flutter Home). Home held 3 s stayed in LumaTV. Home held 10 s at 23:01:45: the supervisor's escape, every LumaTV process gone, LG's Flutter Home up, stub off, flag on, no failure counted, crash bundle `kind: escape`. LumaTV app opened 23:02:50: stub in at 23:02:51, compositor on at 23:03:00, no Flutter Home, escape marks gone (the tmpfs one stays), no LG Home flash seen. Reboot 23:04:13: SSH after 14 s, stub in at 17.3 s, SAM's first Home launch at 29.4 s, native Home at 33.9 s (2026-11-03: 33.5 s), no Flutter Home process, client or NL_HOME_SHOWN, no strike. `check-boot-direct.py --json` FAIL on two criteria: failures 1 (the reboot came 73 s after the app's `compositor on`; the supervisor counts a run that never settled, two healthy minutes, and clears the count after 10 healthy minutes, here at 23:14:46) and the last ("LumaTV is in front"), which reads `homeDrawn` and `bootDirect` from `ctl shell` (see findings). By hand both hold: the front window is the stub's card from WebAppMgr, no flutter-client among the clients, the UI ready, `ui.home.home` true on Nitin's profile. The flag stays on. The 30 s unplug cold start and a reboot after an escape (the "escape of an earlier boot has lapsed" path) were not run.
- Resources at idle Home, 30 s, 4 minutes after the reboot (`bootdirect/resources-idle-home-after-reboot.json`): compositor 171 MB RSS and 23.7 % of one core, UI 54 MB and 7.1 %, helper 38 MB and 1.6 %, the rest under 3 MB each; the stub 32 MB; no Flutter Home (72 to 80 MB when it ran under LumaTV). MemAvailable 879 MB of 1.94 GB, CmaFree 75 MB of 676 MB.
- Untested: the cold start after a 30 s unplug, the boot after an escape, T7, the saver C/D matrix, CEC, the hidden-cursor pointer wake, the wallpaper sink's appId (no wallpaper video is installed: `lumatv vplane status` installed false), the retime clip's picture effect on its own.

Findings:
- `tv-retime-probe.py play` ends in `AttributeError: 'str' object has no attribute 'get'` (line 317): `ctl status` `summary` is a string and the verdict reads `.get("summary", {}).get("holes")`. Judged by hand from the run's evidence, the decoder connected, the kernel read 30 fps, the rate stayed 120 Hz and the sink was hidden and cleaned up; `no_hole` was not computed.
- The Ring's live view: `live session 2 on camera 196 failed: Scrypted sent no picture in time` at 22:37:47 (the bridge answered in 3.5 s of its 8.5 s allowance; no picture for 46.7 s); `no picture shown after 7.9 s` at 22:55:11. It played once, at 22:15.
- Front Door (camera 104), full view: the first start after another camera's view ended fails with "can't play camera: an earlier write to the feeder failed" (three times, each after 0.0 s) and the retry plays, small. Scrypted offers the camera at 1920x2560 (portrait), 896x672 and 640x480, none with codec or rate; the view asks for `h264 640x480 at 0 a second declared` and shows about 10 pictures a second. Back Door: "the feeder went: Broken pipe (os error 32)" at 22:55:56. `evidence/frontdoor/FINDINGS.md`.
- `ctl shell` in c7704853 has no `bootDirect` and `homeDrawn` keys (control.rs answered with `shell_rust_report()` since 8f6c04ab), so `check-boot-direct.py`'s last criterion cannot pass; 7c3c8d36 restores them and is not installed.
- A reboot less than two minutes after a compositor start counts as a failure (`the previous run never settled or ended cleanly`) and the second in a row makes the supervisor refuse LumaTV; a test that follows `compositor on` with a reboot has to wait.
- `ctl journal` keeps 200 lines and does not carry the input-node lines ("(activity only)"); the RAM log does.

## TV session 2026-11-05 (Live TV Tuner, main 7e8b8f43)

Installed 15:37 EST from 7e8b8f43 (origin and forge main) by the standard path; the set stayed in Always Ready, off, throughout. Installed sha256: compositor `6c5ae2575734d606e0c09966967c2aa539658ab4abe35ab866111431d063a0fe`, ui `0db85b2b8c0f5acde8439a60c56349fb2627fb4f00b2b373589129a1d4809413`, sm `65f6ca69eb6da66cbfb139817803d0c1e01b03931fe373894b123c3f64df13da`, helper `817bcb1178c13ef56ec603e1c6e250b0f5e9f12aaecb70ee747c1b0421fe83a1`. Failures 0. Before it the same afternoon: ddfe579c (15:00) and 4ffaba19 (15:29), whose read of the demodulator's report aborted the helper on each refusal.

- Plex's Error 16 on 16.9: its PMT names a picture and a sound that carry no packets, so the tuner sent only tables, Plex's transcoder reconnected for 25 s and the next channel (17.3) was refused as busy behind it. 16.9 is now refused with 503 and 807 in 6.3 to 13.5 s, "not on air" when the demodulator counts no packet errors and "weak signal" otherwise.
- Plex's API, one client 2.1, 16.9, 17.3, 5.1 (tune request to the client's first HLS segment): 5.9 s, failed at 25.1 s, failed (busy), 9.6 s on 429039de; 3.3 s, refused at 7.1 s, 4.3 s, 4.0 s on 7e8b8f43 (3.9, 6.8, 4.3 and 3.6 s with a 720p video transcode). Plex's log has Error 16 for 16.9 only and no "Invalid frame dimensions" (78 in the 14:03 session from an Android client); `/livetv/sessions` was empty after.
- Sweep of the 59 channels: 52 good, first byte median 1.81 s (3.27 s on 429039de), every stream PAT then PMT first. RF 29 was weak (145 to 255 packet errors): 16.7, 16.8 and 66.1 refused for tables not whole in 8 s, 16.9 for no picture. RF 35 does not lock.
- 16.3, 16.4 and 16.9 five times each: 0/5 each on ddfe579c (its 30-minute cache), 4/5, 5/5 and 0/5 on 7e8b8f43. Plex's transcoder at debug level found the stream info 1.5 to 2.5 s after opening 2.1, 17.3, 5.1 and 16.4, with no "Invalid frame dimensions" (1 to 3 a probe on ddfe579c).
- Not done: the Guide data plugin's switch-on in Settings (30311, Plex then the free listings). Receipts: `/data/home/tmp/lumatv-tv-20261105g/` (not in git).

## Home Assistant device: Bluetooth proxy fix, TV sensors 2026-11-05 (night, main ea8f2f49)

Home Assistant's ESPHome entry "LumaTV Bluetooth" held the key from before the TV's key was made again on 11-02, and the proxy's Noise hello carried a 17-character MAC that aioesphomeapi cuts to 16, so a failed handshake read as another device and Home Assistant stopped reconnecting. e79794ae (LumaShow `esphome-api`) sends ESPHome's 12-hex form; Home Assistant then raised its reauth, which took the TV's key (Nitin's OK). `ble-link --standby` is on. f1cf93b1 makes the proxy and TV sensors plugins (`docs/plugins/ha-device.md`).

Helper-only installs by the standard helper start, compositor `84a7091b`, ui `4109df20` and sm `65f6ca69` unchanged: a6ccf051 at 19:30 EST (helper `4fe35234a3804c274c78df679aa9fd960e35f7fe118873c5761787826d148d77`), then ea8f2f49 at 20:38 EST (helper `2c5374638c33dd2e9510ca2e2f8de919d8e34eb7e1058abfd512001461d8103a`, was `aedf49c2`). The migration switched the Bluetooth proxy plugin on; TV sensors was switched on through the Settings route.

- Home Assistant lists `lumatv-ble (84:A3:29:B9:4D:43)` as a passive ESPHomeScanner: 17 to 28 devices, the freshest under a minute old, with the screen on and in Always Ready (3 windows in 2 min 45 s; advertisements 81 to 168 on a6ccf051, 254 to 292 on ea8f2f49).
- The ten `*.lumatv_bluetooth_*` entities exist and update: load and memory every 30 s, temperature every 60 s in standby, and power, screen, app, input (HDMI 2 reads "AVR-S760H") and picture mode within a second of a change.
- Idle cost over 301 s with Home Assistant subscribed: the helper's worker 0.56 % of one core in all; the `ble` thread 11 ticks (0.04 %), `tvsensors` and its two `luna-send` subscriptions 0.
- Untested on the set: the tuner's signal while a channel streams, and the Settings page (ships with the ui of any main from f1cf93b1). `cargo test --test scrypted` fails 2 live tests on main without this work. Receipts: `/data/home/tmp/lumatv-tvtoha-20261105/` (not in git).

## Plex QR sign-in 2026-11-05 (night, main bf40856b)

Installed 20:11-20:14 EST from bf40856b (origin and forge main) by the standard path, with Nitin's app (`com.beb.plxnative`) in front; it was relaunched after. Installed sha256: compositor `28f9286c9035ddeaf52264a519d72974b4d4635b913ad9bcb4ae904b36fcfb24`, ui `e879bdfad03b098dab4ab83bc2ebba4db37bea567475f00d1b8d3c34dc01181f`, sm `65f6ca69eb6da66cbfb139817803d0c1e01b03931fe373894b123c3f64df13da`, helper `2ed2d64527695c91c63bf85a9ffac09cee02549bc494af2b78c529695869e811`. Failures 0; check-boot's activation line is absent without a reboot. f7226459's helper (aedf49c2) replaced this helper later the same evening.

- Guide data's Plex address and token became the Plex account's on the first start: `plex/account.json` 0600 (keys server, servers, token, user), `guide/secrets.json` empty, no `plex.` key left in `guide-data.json`; the client identifier is PlexConnect's `lumatv-LGwebOSTV`. plex.tv named the account (nphilip89) and its server BeastNAS at 192.168.1.69:32400; Plex also lists the server's Docker bridges (172.17-21.0.1) as local connections, so the address nearest the TV's own is taken. Guide data's page says "BeastNAS (192.168.1.69:32400)".
- Settings › Inputs & devices › Plex: "Signed in as nphilip89" and the server; Sign in showed code DFTS with a QR code that decodes from the panel capture to `https://plex.tv/link/?pin=DFTS` (Plex's own QR for a PIN carries the same address). The helper's curl children were seen 2 s apart while the code showed; Cancel went back to signed in. No link was completed and Sign out was not run (it would revoke the token).
- ea8f2f49 keeps the account's server in use while a new code shows (bf40856b dropped Guide data's Plex source for that time).
- Untested: a phone completing a link, Sign out, the Photos handoff (no Photos plugin on the TV). Receipts: `/data/home/tmp/lumatv-plexqr-20261105/` (not in git).

## Antenna meter, Hide broken pictures, H.264 2026-11-05 (night, main f7226459)

Installed 20:15-20:17 EST from f7226459 (origin and forge main; carries 4d01650b) by the standard path, with Nitin's Plex app in front; Plex was relaunched after. Installed sha256: compositor `84a7091bab9a1d56737ff3b601004cfe021f096011e9a9a57bca179d56bedcd6`, ui `4109df20d27000c59b3bb09ac38b44dfe639fe04448c013e90f70c6816351fc3`, sm `65f6ca69eb6da66cbfb139817803d0c1e01b03931fe373894b123c3f64df13da`, helper `aedf49c2d2ab38e2599f373a01621c474bb92257dffb991bfbe1fb8a3b30d949`. Failures 0; check-boot's activation line is absent without a reboot. The helper restart cleared `cameras.testEvents`.

- Antenna meter PASS on the Live TV Tuner page: RF 29 Poor, 17.9 dB, MSE 351, 31 packet errors; RF 27 Good, 34.3 dB, MSE 8, 0 errors (RF 18 27.5 dB and RF 32 31.6 dB also Good). The bar, the word and the best-so-far tick follow the picked channel. On RF 29 the BER reads 16777215, the demodulator's saturated raw value, not a rate.
- Live TV preemption FAIL, twice: with the meter on RF 29, launching LG's Live TV makes the meter yield ("the TV took the tuner", then "Live TV is in front"), but Live TV stays black: `legacy-broadcast-atsc` disconnects after 275-406 ms and videooutput's MAIN sink is not connected. Live TV launched with the meter stopped plays (VDEC connected).
- 34.4 PASS: H.264 640x480 59.94 with AC-3 (stream type 0x1b), first byte 1.54 s; the helper logs "34.4's picture is not MPEG-2: it streams without slates".
- Hide broken pictures stays off by default. Plex's Live TV on 16.1 (RF 29), 60 s each, off/on/off/on: off gave 52 HLS segments, first at 8.5-8.6 s, both times; on gave 0 both times: Plex's grabber left the stream 6.8-8 s after the tune and its transcoder failed to start the session. A direct 15 s stream of 16.1 with it on began at 4.68 s and carried 1.23 Mbit/s.
- 120 Hz gate, 3 cycles, panel 119.9 Hz: home-widgets FAIL 58 dropped, 34 over 20 ms (82996a22: 64 and 38); quick 2 and 2; settings-scroll 18 and 0. First frame 10.7, 12.5, 6.8 ms. Reverting 82996a22's commit hold did not bring home-widgets back.
- Receipts: `/data/home/tmp/lumatv-tunersignal-20261105/` (not in git).

## Tuner page, slate shape, guide fall-through 2026-11-05 (night, main 65976a62)

fc6cf188 went on the set with IdleRegress's install of de53f401 (17:47: compositor `0f805697`, ui `25ec25dd`, sm `65f6ca69`); 65976a62 replaced only the helper at 18:23 by the standard helper start: helper sha256 `f4ffd934e1d6d2141b9e1dc80dd58fbc4cae2c0ea5d8705d33a8e526053b1674` (was `d254cf9b`). Failures 0, settled; check-boot's activation line is absent after a helper-only restart.

- Live TV Tuner page: the channel list (RF heads, reception line with dB, share lost, dropouts, the lineup switch) and *Check every channel* draw; the check ran over all 59 channels in about 3 min from the button. It calls 34.4-34.7 "No signal" at 27 dB: the check listens only to MPEG-2 pictures, so a channel whose picture is not MPEG-2 reads as no signal.
- Slates through Plex's API on channels not seen before: 5.1 (720p60) and 2.2 (480p) open with the tuning slate in their own size, 2.1 (seen) too; no "Error reinitializing filters", Error 16 or "Invalid frame dimensions" in Plex's log (two of those errors at 16:39 and 16:49, 2.1 and 16.7 first tunes). Grabs and client sessions stopped and deleted.
- Guide data with Plex picked first and not set up: the Plex line says it is skipped, the free listings filled 53 of 59. While that fetch ran (25 s) the status showed the last words published, which 65976a62 fixes (covered by the plugin's test; not seen again on the set, as Plex was set up through the API at 18:19 by someone else and left so).
- Receipts: `/data/home/tmp/lumatv-tunerpolish-20261105/` (not in git).

## TV session 2026-11-05 (evening, main 55598bc0)

Installed 16:39 EST from 55598bc0 (origin and forge main; d3d50812 above it is a research note) by the standard path; only the helper changed, compositor, ui and sm are the 7e8b8f43 bytes. Installed sha256: compositor `6c5ae2575734d606e0c09966967c2aa539658ab4abe35ab866111431d063a0fe`, ui `0db85b2b8c0f5acde8439a60c56349fb2627fb4f00b2b373589129a1d4809413`, sm `65f6ca69eb6da66cbfb139817803d0c1e01b03931fe373894b123c3f64df13da`, helper `9b5c486b54c1df8ce8dbcb35075dda310810fe679b2e73a8bd57f8324d185244`. Failures 0, settled; the set ended in Always Ready, off, with the Live TV Tuner and Guide data plugins on.

- Slates through Plex's API (one client): 2.1 shows the tuning slate, then the picture, in 2.0 to 3.3 s. 16.3, 16.7 and 16.8 show the tuning slate, then the weak-signal slate with its wait and dB (16.7's picture came after 32.7 s, 16.3 and 16.8 had none in 35 s). 16.9 shows tuning, weak signal, then "No signal" at 45 s and ends cleanly; Plex asks again and gets a new tuning slate. Plex's log has no Error 16 and no "Invalid frame dimensions" in these runs. Where the slate and the picture differ in size or format (2.1 on its first tune after an install, a 1080 slate to a 720p picture; 16.7's picture), Plex's transcoder logs "Error reinitializing filters" and restarts its session at that point; the client stream goes on.
- RF 29's channels are not stable in LG's own list: it flips between 16-1..16-11 and 66-1 (WYGA-CD) and 29-1..29-12 with empty names (ids `1_29_29_N_0_0_0`). The list read 29.x at 16:39, so Plex got "no such channel" for 16.x, and 16.x again at 16:45 after a tune of 29.1. LG's channel database log (`/var/db/main`, copied read-only) shows 4 flips to 29.x and 4 back since 02:41; four RF 29 tunes at 16:47 to 16:51 (16.3, 16.7, 16.8, 16.9) wrote nothing. Nothing writes the list but LG; whether the tuner's SCAN pipeline or LG's own background tuning triggers a flip is not shown.
- Settings › Live TV Tuner shows the messages switch but not the channel list or "Check every channel": `settings/pages/tuner.rs` lists only the `tuner` and `addresses` sections, so the helper's `channels` section has no page. Not run.
- Guide data on through Settings (zip 30311). Plex is not configured: there is no Plex connection on the TV (no Photos plugin) and the plugin fetches nothing while Plex is picked without an address, so the sources are the free listings only. Status "53 of 59 channels have online listings"; `xmltv.xml` has 10922 programmes over 7 days (107 before). The LumaTV Live TV guide and banner were not opened (the Guide key does nothing on Home and Live TV would take the tuner).
- 120 Hz gate, 3 cycles, pop-ups off: home-idle and home-dpad pass (0 dropped, 0 over 20 ms). quick 1 dropped and 1 over 20 ms, home-widgets 1 dropped and 1 over 20 ms (7 with the still screens), settings-scroll 1 dropped and 0 over 20 ms. By eye, Settings opened from the quick panel goes from the panel alone to Settings alone with no frame of both (captures 0.25 s apart), and Home's dock goes from luma 81.9 to 71.3 in one step between 0.09 and 0.34 s after the key that moves focus off it.
- Idle Home, 60 s, 120 Hz: 18.04 % (compositor 9.5, UI 8.54) after a shell restart and 14.44 % in a repeat, against 7.92 %; 36.3 and 32.2 flips a second against 23.5. The cause is not found.
- Receipts: `/data/home/tmp/lumatv-tv-20261105i/` (not in git).

## Plex Live TV 2026-11-05 (a559ccb3 installed)

`base.livetv` switched on at 11:08 EST through the helper's settings API, the write Settings' "Share the antenna tuner" makes; the helper is still the installed `3c4259b902888c2ea2d30e7ba44e4e62f6ee0f35bd747b8fc7549540b7e0b4b4`. From BeastNAS, `discover.json` (DeviceID `77CF7C46`) and `lineup.json` (57 channels) answer on the TV's port 5004.

- Plex 1.43.5 on BeastNAS (Plex Pass), set up through its local API: device 4 `device://tv.plex.grabbers.hdhomerun/77CF7C46` with Transcoder Quality "Original format" (`transcodeProfile=none`; the facade sends the broadcast as is); DVR 5 (`b1a08178-995f-496b-813c-8afaa223ab77`) on "Local Broadcast Listings (156 channels)" for 30311. Plex's channel map matched 53 of the 57 channels; those are enabled and all have listings for the next 24 h. 35.2, 35.3, 36.4 and 66.1 have no guide match and are off. Undo: `DELETE /livetv/dvrs/5`, then `DELETE /media/grabbers/devices/4`. Device 1 (a DIRECTV tuner, dead since 2025-10-13) predates this and is untouched.
- Stream: Plex's tune of 2.4 answered in 4.6 s and streamed 82 s (11:19:01 to 11:20:22). 2.50 MB left the TV in 10 s; Plex cut one HLS segment a second, MPEG-2 720x480 29.97 and AC-3 stereo at 2.4 Mb/s. Cancelling the grab ended it. After it: Active, Home in front, no `tv` pipeline, last channel `1_32_2_4_0_0_0` (its value before the probes), the lineup unchanged. The stream was of the last channel itself, so the restore to another channel is still untested.
- Plex's transcoder could not create a session, so no Live TV could start: `/tmp/Transcode` on BeastNAS was root-owned (the same error since at least 2026-10-25). Duplicacy's `init.sh` runs `chown -R 0:0 /cache`, its `/cache` is the host's `/tmp`, and it starts 31 s after Plex makes the folder. Given back with `chown -R 99:100 /tmp/Transcode` at 11:18; Duplicacy takes it again at its next start until its cache is a folder of its own.
- Untested: watching in a Plex app (the test drove Plex's API; the server's remote address answers), a recording, a stream with the TV in standby or Live TV open. Receipts: `/data/home/tmp/lumatv-tv-20261105-plex/` (not in git).

## TV session 2026-11-05 (afternoon, main 429039de)

Installed 13:49 EST from 429039de (origin and forge main; b902b4bc above it is docs only) by the standard path, the panel already woken. Installed sha256: compositor `198db06a66805db75482f9f018f53bf21dac0d3204fefb1ccdf634b3c7f4e09a`, ui `e956df12a54ec2b002bb713dc1092b333676853b9992cda6750ed5f77c2a78c6`, sm `65f6ca69eb6da66cbfb139817803d0c1e01b03931fe373894b123c3f64df13da`, helper `5a1a58b341a6820241e3f33284b61deae456e843bb4225296da8b8889e1da65f`. Failures 0, settled. Before it, a helper-only install of f0889a3d (helper `55d5d3fd...`, 13:21) carried 3176af1b.

- Tuner takeover, one client (this host) on /auto/v2.1, then v5.1 while it streamed, then v2.4 right after closing v5.1: all 200, no 503. `streams X after N s` read 3.3, 3.4 and 3.5 s on f0889a3d and 3.4, 3.2 and 3.4 s on 429039de; the 2.1 stream ended the moment 5.1 was asked (10.4 MB in 8 s). Plex's DVR tuned 2.4 and changed to 2.5 on both builds (`streams` after 3.2 and 3.4 s, then 3.0 and 3.4 s) with no "all tuners in use". Device 4 stayed alive.
- Migration: the log says `base.livetv carried over to the Live TV Tuner plugin, on`; `plugins/enabled.json` lists `live-tv-tuner` under `firstParty`; discover.json, lineup.json (57), lineup.m3u and xmltv.xml answer. Settings › Inputs & devices › Devices › Live TV Tuner shows the switch on, status, name, answered networks and the three addresses. Its Always Ready row appears only with Always Ready off, so it is not on screen.
- Seen on the set: a toast is one compact pill at the bottom centre and rises from the foot; the Themes gallery previews on focus, OK applies and Back returns; a category switch draws about 57 frames; the Smart home card holds 48 items (2 cameras and 46 things); the weather card and view show units and hour labels from Home Assistant's Pirate Weather. Idle Home: LumaTV's saver took the screen at 2 min 40 s, before Home's own 5 min dim, and the panel ramp ran 75 to 64 over the next 5 min. The volume bar's format glyph needs a volume key, which writes to the receiver, so it was not tried.
- `check-boot --now` says FAIL on "worker activated the compositor" as on the last install (a manual install runs no boot worker). Theme, tokens, layout and profiles are byte-identical to before. The set was left in Always Ready, off. Receipts: `/data/home/tmp/lumatv-tv-20261105f/` (not in git).

## TV session 2026-11-05 (midday, main 543ba636)

Installed 12:41 EST from 543ba636 (origin and forge main; 4ba6a327's no-flip change and the Plex handoff) by the standard path, with the panel woken first (Nitin had powered the set off by remote at 12:16; Active Standby). Installed sha256: compositor `d8c70cf7a937ed760a3e81e050036369f72fc0f2ae4a0c54bb3f36758b4f3955`, ui `9a60717e253576a06aff5422ff87e1a8d034eb05db4a369315e891475f6afdb0`, sm `65f6ca69eb6da66cbfb139817803d0c1e01b03931fe373894b123c3f64df13da`, helper `04ce2af6dd1c28b41c53267893c25baeb86419081169b232af2758ce53603246` (a559ccb3's was `3c4259b9...`; the helper source did not change, so the build is not byte-reproducible), feeder `0f99db547431a44ba558b76d32d63d018d6c299c4d671874e9f7f6710bdb1904`. Failures 0, settled. `base.livetv` stayed on; `discover.json` and `lineup.json` (57 channels) answer on port 5004 with the panel on and in standby. No Plex stream was active at install or after.

- 120 Hz gate, 3 cycles, pop-ups off, panel 119.9 Hz (session 10 in brackets): home-idle PASS; home-dpad PASS, 0 dropped, 0 over 20 ms (1); quick PASS, 0 and 0 (1 and 2); settings-scroll FAIL, 8 dropped and 1 over 20 ms (3 and 2); home-widgets FAIL, 5 dropped (0 in the trace) and 2 over 20 ms (0 and 6). First frame 8.0 ms on home-dpad, 11.2 quick, 15.0 settings-scroll, 9.2 home-widgets.
- `LUMATV_KEEP_UNCHANGED=0` on settings-scroll and home-widgets (a line in `surface-manager.env`, one cutover disable/enable): worse, 19 dropped and 30 over 20 ms, and 10 and 7. The file and the compositor were put back as found.
- Idle Home, 60 s, 120 Hz: compositor 5.69 % and UI 2.23 % of a core, 7.92 % together (session 10: 7.84 %), 23.5 flips a second, 38.1 ticks, GPU 12.4 % busy.
- Home screenshot after the run shows nothing wrong. The set was powered off again at the end, as found. Receipts: `/data/home/tmp/lumatv-tv-20261105e/` (not in git).

## TV session 2026-11-05 (idle and 120 Hz gate, main a559ccb3)

Installed 10:02 EST from a559ccb3 (origin and forge main), panel on at Home, Nitin's profile, `base.livetv` untouched (off). Installed sha256: compositor `de6fdce02524bad5df123634c4874466c828c66fa9c83cf52c61c3679063c9ed`, ui `6b0b0be04de5564817cc467914ae9fa477679f7bbfc80d62dcbb6c0e5af9df89`, sm `65f6ca69eb6da66cbfb139817803d0c1e01b03931fe373894b123c3f64df13da`, helper `3c4259b902888c2ea2d30e7ba44e4e62f6ee0f35bd747b8fc7549540b7e0b4b4`, feeder `0f99db547431a44ba558b76d32d63d018d6c299c4d671874e9f7f6710bdb1904` (staged by the install). Failures 0, settled.

- Idle Home, 60 s, 120 Hz: compositor 5.34 % and UI 2.50 % of a core (7.84 % together, target 8; 7.17 + 4.36 = 11.53 % before), 22.8 flips a second, 36.8 ticks a second (1.6 per flip; 5.1 before), 0 flips at every refresh, GPU 11.9 % busy. The weather reading was not available to the probe, so its flips and animating checks read "?".
- 120 Hz gate, 5 surfaces, 3 cycles: home-idle PASS; home-dpad FAIL (1 burst over 20 ms), quick FAIL (1 dropped, 2 over 20 ms), settings-scroll FAIL (3 dropped, 2 over 20 ms), home-widgets FAIL (0 dropped, 6 over 20 ms). Before: settings-scroll 10 dropped, home-widgets 1, quick failing, home-dpad passing.
- The first gate start was refused: a 3 s panel reading of 178.7 Hz; a re-reading gave 120.3 Hz and the gate ran.
- Home screenshot after the run shows nothing wrong. Receipts: `/data/home/tmp/lumatv-tv-20261105d/` (not in git).

## TV session 2026-11-05 (after midnight, main 1fdaab34)

Installed 23:57 EST from 1fdaab34 (on origin and forge main), panel on at Home, Nitin's profile, through `build-tv.sh`, `tv-first-light.sh deploy`, cutover disable/install/probe/enable, `tools/lumatv`, the launcher files and the helper. Installed sha256: compositor `3ab32dc1c4aeec4af3893258739f170192e04a81829277bf74d1586be6f0eb29`, ui `d22be363708cb134fc643c08497576c1648d3c20c1def2d77fb07b4a8856566a`, sm `65f6ca69eb6da66cbfb139817803d0c1e01b03931fe373894b123c3f64df13da`, helper `9b76a93fdc8df4f9e24ea071508182f52362fb552a687b9db48dddaf873d1eed`, tools/lumatv `56899321dcf6b4f7583ab015a0182a61b5a9d45dc70c3e63187a3dc1d9c347b4`; native stub program `f2820100e25ae3e93049647e339b5b8c4baa81403ce31c5232e56e5db5a8809e`, copied to the set but not kept. Receipts: `/data/home/tmp/lumatv-tv-20261104f/`.

Checks:
- Install health PASS: live, mounted, persistent, failures 0, settled; `check-boot.py --now` PASS.
- Native Home stub FAIL (16 PASS, 1 FAIL, 1 not run, 32 s): RSS 52 kB and PSS 40 kB against 2 MB (web stub 32.4 MB and 15.3 MB); swap, SAM type, one process, mapped card, Home in front, three launches, preload, the Home key over HDMI 2, the saver and its end, and no Flutter Home all PASS. `launch-over-app` FAILED (a luna-send launch of Home did not bring Home in front within 6 s over HDMI 2). The wake was not run: LG's panel refresh was due. The web stub is back; boot direct stays on (kind web).
- Retime FAIL (visible). Nitin watched the `restore --clip25` run at 00:10:30: the colour changed, the screen flickered, the colour changed again, then Filmmaker returned. Picture settings polled at about 12 Hz across it: `colorGamut` stayed `auto` and `localDimming` `low` throughout; `pictureMode` went `filmMaker` to `game` twice (the 25 fps claim, then the retime clip; `dynamicRange` `sdr` to `sdrALLM`), with colorTemperature -50 to 0, gamma high2 to medium, backlight 75 to 90, color 50 to 55, and back. A whole-screen clip and a 256x144 clip write the same set of picture rows. The probe's own `pq_no_pig` verdicts do not see this, and its positive control (`detector_works`) came out false. The retime is off.
- Retime rate: 100 Hz held, then 120 Hz 2.8 to 3.5 s after the release; `play` and `control` kept 120 Hz.
- Front Door (camera 104) full view right after Back Door's: PASS. The claim was granted at 00:12:50, the first picture came after 159 ms (helper) and 176 ms (UI), main stream 1920x2560 at 25 a second in a 810x1080 window at 555,0, 397 pictures in 16.1 s with 0 lost.
- Idle Home, Nitin's profile, saver off, 60 s without a key, sky moving (no sky fix in this build): 119.91 flips a second, UI frames 119.91 a second with 0 empty; compositor 27.8 % and UI 8.3 % of one core, load average 14.7.
- Untested: the native stub's wake, the picture colours of the retime with a different picture mode, the top bar's centring and popup placement, the Smart home card without its heading.

Findings:
- The helper's `lumatv-gfn-feeder --serve` stays up while a camera pop-up plays, and `tv-retime-probe.py play` then answers "not ready"; pop-ups off does not remove one already up.
- Back from a camera's full view returns to Home, not to the Cameras grid.

## TV session 2026-11-05 (overnight, main b1858b27)

Installed 02:42 EST from b1858b27 (on origin and forge main) through `build-tv.sh`, `tv-first-light.sh deploy`, cutover disable/install/probe/enable, `tools/lumatv`, the launcher files and the helper. Installed sha256 (first 8): compositor `df040047`, ui `65b703e4`, sm `65f6ca69`, helper `d5de74e2`, `tools/lumatv` `56899321`. Native stub program built from the tree: `1a9e47e2`. Receipts: `/data/home/tmp/lumatv-tv-20261105a/`. `ctl retime` no longer exists. The TV ends in Active Standby with boot direct on and the web Home stub.

Checks:
- Install health PASS: live, mounted, persistent, failures 0, settled. `check-boot.py --now` ends FAIL on its boot-line criterion alone (no reboot since the boot began at 23:04).
- Native Home stub FAIL twice (17 PASS, 1 FAIL, 1 not run, 33 s): `launch-over-app` (a launch of Home over HDMI 2 is not heard by the compositor, front stays HDMI 2), wake NOT RUN (LG's panel refresh due). RSS 52 kB, PSS 40 kB. The web stub is back; no reboot with native was tried.
- Camera rate PASS on the clips: 25 declared as 30 holds 120 Hz (decoder 30), the unchanged 25 clip goes to 100 Hz and holds it, 30 and 60 fps clips hold 120 Hz (decoder 30 and 60). The real camera (196, 1280x720) was in family in the second run: re-declared, decoder as declared, 120 Hz during and after, 15.1 pictures a second.
- `isGameMode`: picture mode (read-only poll, about 12 Hz) is filmMaker before and after, and `game` for the whole of every clip and of the camera's full view (colour temperature -50 to 0, gamma high2 to medium, backlight 75 to 90, colour 50 to 55). Gamut stayed `auto` and local dimming `low`.
- Weather memory probe PASS with `LATE=1` (the verdict is on the row 10 s after close: UI Pss +0.9 MiB, layer files +0, helper worker +0.9 MiB, compositor RSS below baseline). A run without `LATE` failed on compositor RSS alone (203 MB against 186 MB + 8 MB, 5 s after close); the compositor's baseline moved between 147 and 273 MB across runs. GPU KiB not readable.
- Idle Home, Nitin's profile, 60 s, saver off: compositor 7.17 % and UI 4.36 % of one core (11.5 % together, target 8, FAIL); session 6 baseline 27.8 % and 8.3 %. 24.2 flips a second, panel 119.91 Hz, GPU 13.6 % busy.
- 120 Hz gate, 3 cycles: home-idle and home-dpad PASS, quick, settings-scroll and home-widgets FAIL as in session 5. Dropped: settings-scroll 10 (5: 6), home-widgets 1 (5: 4); burst over 20 ms: quick 2 (3), settings-scroll 11 (12), home-widgets 15 (9); quick burst end 192.9 ms (176.4).
- Prime Video (`amazon`) is in the dock. The dock also lists HDMI 2 twice.
- Standby 03:04, held 16 min, `powerOn` 03:20: Home (LumaTV's) in front, failures 0, `homeDrawn` true. `power/turnOnScreen` answered -102 in Active sub state; the wake did not need it.

Findings (probes on main that do not run on the set as written):
- `tv-camera-rate-probe.py` imports `statistics`, which the set's python lacks; only `mode()` is used.
- `wx-memory-probe.sh` looks for a process named `lumatv-rustui` (it is `lumatv-ui`), reads `--shm` from the command line (the UI gets `LUMATV_UI_SHM` in its environment), calls the compositor binary without its loader, and measures the first `lumatv-helper` process, which is the 220 kB supervisor and not the worker.
- Picking the weather card needs Home's focus on the status bar; after a run the focus stays on the card and the next run opens another card.

Recovery: `lumatv homestub-kind web`, `lumatv boot-direct off`, hold Home 10 s.


## TV session 2026-11-05 (morning, main 29bd61a9)

Installed 04:53 EST from 29bd61a9 (on origin and forge main), by the same steps as the overnight session. Installed sha256 (first 8): compositor `13f13dea`, ui `e3d02d16`, sm `65f6ca69`, helper `03bc584f`, `tools/lumatv` `56899321`, camera feeder `0f99db54` (was `0f720bff`). Receipts: `/data/home/tmp/lumatv-tv-20261105b/`. The web stub stays; the TV ended in Active Standby, boot-direct on, failures 0.

The install steps did not carry the feeder, so the ES pipeline was missing on the set: the first `picture` run played nothing through the ES player (the old feeder prints its usage for `--pipe es`) and still reported the mode kept. The feeder built from main (`gfn/feeder/build.sh`) was staged with `feeder.sh update` into the app payload and `/var/lib/lumatv/bin`; its libraries were left as installed. The feeder is only updated by a package install or the boot-time update, so any install from main needs this step when `gfn/feeder` changed.

Checks, after the feeder update:
- `tv-camera-rate-probe.py picture`: NDL (control) takes `game`; the ES player, with and without low delay, keeps `filmMaker` (about 10 readings a second) and returns to it, display low delay on, 118 to 122 Hz (120 band) while playing.
- `camera`: camera 88 (`--downs 0`), 418 pictures in 15.2 s (27.5 a second), 0 refused, 0 lost, `filmMaker` for every one of 304 readings, 120 Hz during and after. Camera 196 (the default `--downs 2`) sent no picture in time in both attempts, so it proved nothing. Before the feeder update, camera 88 took `game` for the whole view with display low delay on.
- `wx-memory-probe.sh`, as in the repo and without `LATE`: VERDICT PASS (closed UI Pss 29.6 MiB against 31.1 baseline, helper RSS 27.6 MiB against 24.1, compositor RSS 161 MiB against 196).
- Dock: Prime Video (`amazon`) once, HDMI 2 once (`shots/02-home-dock.png`).
- Standby, held 91 s, `powerOn`: LumaTV Home in front, `homeDrawn` true, failures 0.

`tv-camera-rate-probe.py` still imports `statistics`, which the set's python lacks; a one-function shim in `PYTHONPATH` stood in.

## TV session 2026-11-05 (6be749ee installed)

Installed 06:12 EST from 6be749ee (on origin and forge main; includes 8a0bb604's NDL fallback and f82907e6's feeder staging) by the standard path: `tv-first-light.sh deploy`, then `cutover.sh` disable, install (which now updates the feeder), probe, enable, plus tools/lumatv, the launcher files and the helper. Installed sha256 (first 8): compositor `c2ccb7ab`, ui `71f00561`, sm `65f6ca69`, helper `0f9efe04`, camera feeder `0f99db54` (the same bytes as the previous install; the set's copy matches the bundle's `HASHES`), `tools/lumatv` `56899321`. Receipts: `/data/home/tmp/lumatv-tv-20261105c/`. The web stub stays; the TV ended in Active Standby, boot-direct on (marker 2), failures 0.

- Ring (`tv-camera-rate-probe.py ring`, one try): camera 196 played; the bridge answered in 3.5 s and the first picture came 5.7 s after OK (the helper's own count: 2067 ms after the bridge), 811 pictures in 54.2 s (15 a second), 0 refused, 0 lost. Panel 120 Hz during and after, pictureMode `filmMaker` for all 1721 readings and after Back, display low delay on. The helper logged the view ended after Back and did not dial again. Back during "Connecting..." (before the first picture) was not exercised.
- Full view of Back Door (103, 2560x1920) and Front Door (104, 1920x2560): first picture 318 and 237 ms, 21.9 and 20.8 pictures a second, 0 refused, `filmMaker` throughout and after, 120 Hz. Both loads were `transportType 283` container ES (the ES player); no NDL fallback line was logged.
- Camera list popup scrolled to its last row (Downstairs Door Camera, "No picture") and the Smart home card opened and walked: the helper logged no line for camera 196 after the probe's own view.
- Standby, held 91 s, `powerOn`: LumaTV Home in front, `homeDrawn` true, failures 0, then standby again.

`check-boot.py --now` fails its "worker activated the compositor" line after an install without a reboot (no boot worker line yet); the compositor was live, mounted, persistent with 0 failures.

## Current maintenance state (2026-10-31 EDT)

The proposals reuse existing Lucent CSS, Manrope and audio assets. Seven 1920×1080 scale-1 renders were inspected in Cody’s visible shared Chromium: `shots/review-toast-dark.png`, `shots/review-toast-light.png`, `shots/review-audio-atmos-dark.png`, `shots/review-audio-dts-dark.png`, `shots/review-audio-dtsx-bright.png`, `shots/review-audio-dolby-light.png` and `shots/review-audio-stereo-dark.png`. Toast proposal is approximately 320×65 px with 24 px text and one bare check, versus the old 520–760×96 px and 27 px title with a 64 px tile. Audio uses original PNG glyphs left of the number and track in one floating group at the existing bottom position. Light/dark and 200% text showed no overlap or overflow; fonts loaded, browser errors were absent and conservative ink-contrast bounds exceeded 7. Evidence: `/data/home/tmp/lumatv-wake-install.ms6eh5iv/review-render-proof.json`. These are illustrations, not TV acceptance or behavior changes.


Both keyboard tasks are complete. The compact-toast and audio proposals were approved and implemented in source, with host-native evidence in `/data/home/tmp/lumatv-ui-proof.68u1vel0`; they are not installed or accepted on the TV. The toast defaults to bottom centre with padding and uses existing Settings position controls. Transient LG feed 28737 reaches the toast only, not NoteLog subscription, history or unread count; genuine TV, plugin and AI entries remain. The newest toast replaces the current one and resets its deadline; older toasts do not resurface. Original audio PNG glyphs appear left of the number and bar, with no invented glyph for PCM, unknown formats or mute.

R4 is frozen and locally reviewed/exercised at /data/home/tmp/lumatv-f5-renderer-packet-r4. Entry SHA3e5fd3953c3c67aae80d849b0ab6187f7c3df9300d1336104b0d86614a41cd5b; scope-receipt-r4.json SHAb006de5f91f6f88dfa5cfc06af322ffee5141ffdbfdd4296c6f0e10b16537c37. execute-command.txt SHAc4596739ce95df9eca054f4df94ac85c0f9152536b09a7aa7b461d78be977735 hashes then compiles the same entry bytes. Entry/receipt are regular single-link0400 files. Direct Fix it offline authorized preparation only, not installation or transferred permission. No TV action or request is pending here.

Coordination03:20 EST November1: Marquee lease is RELEASED after reported stable0.10.0 runtimefce9888a deployment,54 matched files and native smoke. Final observed state was Home, Stats hidden, video_planes=0. No fresh refresh/divider read followed the earlier bounded capture;120/divider1 and8.3ms output remain historical evidence only. Zero video planes are not empty-media proof or interruption consent. Preserve subtitle sidecar ABI6 with epoch-tagged readiness publication in later alignment.

The UI-feature artifact /data/home/tmp/lumatv-foreground-pacing-20261031/lumatv-compositor, SHA256904c8e93a985aa25feb07afac8fdde2f0796b67317ac431ef86277e4edbcb6c0, is SUPERSEDED/NOT READY and ineligible for installation. It is not an authorized substitution for pinned legacy f5/R4. Toast/audio artifacts remain separate and uninstalled. Native callbacks and LG video-family ownership remain unchanged: divider1 follows100/119.88/120, not independent120-over100. No panel, Home-global120 or optical-seamlessness claim follows.

The existing final f5 replacement already corrects the old904 review findings. Independent narrow review of foreground-pacing-source-20261031-final.tgz confirms webos_shell.rs:114–130 recomputes app/property/window-type changes and :80–86,100–110 recomputes changed nongroup card state, including minimized→Maximized/Default. Archived tests/refresh.rs:229–260 explicitly covers these transitions. Existing legacy-tests.log records9 refresh,11 callback and2 control/capture tests passing; cross-build-legacy.log records a successful release build. These are historical records, not new runs.

Fresh SHA256SUMS-legacy verification passes for existing lumatv-compositor-legacy f5c864ae1e869da3e2f60af14faca77ef51664254c8043652dff84a2fbf3463a, the same hash pinned at frozen R4 scope-receipt-r4.json:18–20. No second implementation, rebuild, artifact substitution or packet edit is needed for these findings. Archived source/build records are an association, not independent reproducible source-to-binary proof. R4 remains separately unapproved and not hardware-accepted. Native Qt host gating supports no production shell change; it does not establish TV GPU-slot causality or video-wallpaper/all-config behavior.

Native120Pacing produced no analysis: its latest wake failed with HTTP400 before an answer, so no slow analysis is running. It remains the sole authorized deep-task; no replacement worker or role change was made. The Marquee caller reports no pending HomeLabber request; that does not transfer unused R3 permission or authorize R4/retained-HDMI interruption. Any future TV access requires fresh joint coordination and exact authorization. Current RESUME/HANDOFF status supersedes archived coordination prose; preserved source/binary archives and frozen packets remain unchanged.

The current source menu-pacing map and graphics evidence index are recorded in `docs/research/framerate-result.md`, Current foreground pacing policy. Ordinary overlays inherit the underlying eligible card, so foreground Marquee gets nominal120 while Home/system overlays retain startup base60; selected Qt animations are frame-driven but not universally120. The existing local refresh protocol smoke passed all9 cases. This does not establish current TV mode, unique120 pictures, global Home performance or direct-scanout device acceptance.

Local material/theme extension is separate from frozen R4 and all old artifacts: preserve Clear/Frosted, derive Liquid from the actual native Marquee topbar and Glazed from LumaShow native card/sheet rendering, add independent Strength beside Depth, and add20 light/20 dark palettes. The native Themes gallery belongs under Home & look. Nitin selected immediate focus preview, OK confirmation and Back restoration of the last confirmed theme. No Echo Show screenshot/device access is needed: Nitin replaced that request with a source audit. Shared Lucent adoption remains conditional on Nitin approving actual LumaTV renders; no shared-language edit is authorized yet.

The gallery uses the effective native text scale for its column count, not theme JSON alone. Theme thumbnails composite each palette’s translucent roles over its own canvas and sheet. Catalog text roles, including Ink3 headings, target7:1 on those resolved surfaces; arbitrary video still needs the existing reading fallback. Protocol14 adds outward edge-lens and tint-gradient fields, so the client and renderer must be built as a matching pair; no new UI binary substitutes for a frozen protocol/payload packet. Native Mesa captures are local rendering evidence, not TV timing or hardware acceptance.

Native startup uses /usr/bin/surface-manager -platform eglfs_webos with captured inherited LD settings. R4 requires both native-alias and installed-supervisor executable identity, the guarded private loader, all-LD/duplicate checks and a fresh stable ARM ELF32 shared-object header/hash proof for libsystrim. Pinned ELF64 loader was exercised locally in existing qemu: explicit private library path overrides LD_LIBRARY_PATH and an ELF32 preload is ignored. Actual TV preload/proc evidence remains unobserved; header/class compatibility is not vendor provenance, full supervisor trust or complete loader isolation.

The exact saved Home media profile has four retained HDMI2 rows and six occupied input/audio resources; it is not empty or proven idle. R4 rejects app/foreground/unknown/malformed state and full-record drift before disable; postrestart IDs may change within the same permitted kind. Future scope must explicitly allow possible background input/audio interruption and a fresh exclusive lease; snapshot checks are not atomic stream exclusion. Actual inspect and capture-based checks passed with sockets forbidden. Independent startup/media reviews found no remaining narrow blocker after full-header/inode corrections; guarded settlement/rollback transitions were exercised with explicit local stand-ins, not hardware. Renderer/R8/payloads are unchanged, and f5 remains NOT installed.

Picture-mode selection sends settings.pictureMode through LG setSystemSettings without a dimension selector, matching the recorded r19w immediate-change path. Dimensioned writes remain appropriate for per-mode controls, not mode selection. The generic compositor/native Luna bridge forwards that payload unchanged; it does not require or inject a dimension. The shared Sio writer discards stale context and refreshes remembered values/descriptions after acknowledgement or the bounded two-second guard. Dependent controls require fresh native mode, input and property availability.

Quick Settings and Picture use LG's visible/active choices; the legacy fallback is restricted to confirmed SDR with an absent descriptor. Popup selections retain their displayed native value through descriptor reordering. The shared borrowed caption formatter retains existing names and LG's proven dolbyHdrCinemaBright → Cinema Home; conditional Dolby captions are not guessed. Source is verified on the actual Rust/Mesa host, not installed or included in frozen R4.

The current saver source is rustui/ui/src/system/saver, with system/layer.rs and shell.rs owning presentation/input dispatch. The start deadline is LumaTV's screensaver.afterMin (5 min by default): the compositor runs LG's screen-saver nop timer at it, and LG's option.screenSaverTimer (3/10/20/30 min) is no longer shown or written. Native Screen Saver state is approved by LG's idle/media policy; a tvpower vote question alone is not approval. Home-owned negative voting stays Home-only; an app saver must wait for LG-confirmed Screen Saver so native playback/game vetoes remain authoritative.

LG's idle settings as read on the set on 2026-11-09, in Active Standby (/data/home/tmp/lumatv-idletimers-20261109/lg-idle-settings.json): option.screenSaverTimer 3 (checkChangedScreenSaverTimerByUser default), general.screenSaverAd off, time.automaticStandBy 0, time.noOperationAutoOff off, time.autoOff15Min on, time.autoOff2HourOnTimer on. The idle-timer change writes none of them; after its install each reads the same.

Native UI checks reuse tests/rust_settings_host.py and tests/rust_home_host.py with the real lumatv-ui binary and Mesa. Helper screen-state replay proves UI behavior, not elapsed hardware timeout or individual app vetoes. The current ARM compile commands are compositor/tools/build-tv.sh lines26 and33; the full script also rebuilds deploy staging, while rustui/tools/build-tv.sh targets the older lumatv-rustui client. New UI/platform changes remain separate from the immutable R4 packet.

Current UI corrections pass 1094 affected UI tests (two ignored; 162 unchanged Home tests filtered), all 406 compositor library tests, and both production ARM builds. Native-host evidence covers SDR/Dolby arrows, explicit mode selection, confirmed readback on reopening and app-native saver key/pointer wake. Real mapped-app regressions cover wake isolation and pre-existing held-input ownership. Proof is retained at /data/home/tmp/lumatv-ui-proof.68u1vel0; private native-ui-fixes source/ARM archives supplement the resume handoff, not an installer or publication. Actual-TV movie mode switching, elapsed idle timeout and playback/game veto acceptance remain outstanding.

Parent local trace report: /tmp/marquee-readonly-20261101-{sched.gz,ring.json,capture.log}, monotonic18658.566782..18664.569939,374216 events,0 overrun; 718 draws/717 flips and two16.7ms intervals amid8.3ms output. late/lost/missed counters were0, so those counters do not establish zero stutter. Main-thread runnable/blocked timing is correlation, not sole cause; overlapping Mali slot events invalidate naive summed GPU attribution. No app/callback/governor/panel change follows from this sample.

The preserved source has no previously successful standalone renderer-only host CLI. Proven boundary is renderer_cutover(ctx) with the R8 transport: /tmp/lumatv-historical-stage.TyUJ9M4D/renderer-fragment.py:89-116; wake-maintenance-evidence/events.jsonl:23-54, attempt-923dafccaf6845f8927a9f5b434d39d2. Three commands exited0; two health records and renderer-cutover=healthy identify installed compositor6fe8bae..., not f5c864. Historical staging was deleted at event55. wake-maintenance.py:1328-1348 offers no renderer-only mode, and execute():971 onward continues into tools/wake/trial/coldboot; its enclosing entry must not be replayed for renderer-only work.

Historical commands below are provenance, not current execution instructions; their temporary stage was removed:
```sh
LUMATV_D=/tmp/lumatv-renderer-XXCdjMIc/renderer sh /tmp/lumatv-renderer-XXCdjMIc/renderer/cutover.sh disable
LUMATV_D=/tmp/lumatv-renderer-XXCdjMIc/renderer sh /tmp/lumatv-renderer-XXCdjMIc/renderer/cutover.sh install
/media/developer/apps/usr/palm/applications/org.nphil.lumatv/tools/lumatv compositor on
```

R2 request `179715b6-e14a-4347-af5f-08b3ccfbcb0b` was APPROVED then FAILED before mutation, change `fb6f79b1-4d44-46d0-8e1b-637f70652148`, exit1 after1.7s. Local attempt-1606d622abce49a5b01f15b43c2b209c/events.jsonl contains only four read-only file/hash checks: brand matched; tools/lumatv76310050 differed from expected d22a3ced. No upload/disable/restart occurred. The original permission is consumed, not denied.

At 01:27 EDT November1 the parent explicitly released its TV lease after reporting native Marquee37d8d0f4 deployment, 54 matching payload hashes, successful rk18700 dialogue-enhanced Opus2-channel playback and seek-preview cancellation, followed by video[]. IPK SHA c9e95defb396b62062fd7405551606c135d4da318a694fb28ddfe420162b7812. Temporary UI120/tick8.333333 is parent-reported; automatic pacing and zero-stutter acceptance are not claimed. Lease release is not permission for platform execution. No TV calls or new approvals occurred here; frozen packets remain unchanged.

Foreground Marquee f5c864 remains NOT installed or TV-accepted. Parent’s ONE corrected-request permission remains UNSENT/UNUSED, not standing or transferable. No prompt or TV action during human use. This token retains no-new-requests; consumed R2 cannot be replayed. Nitin subsequently selected Fix it offline here, permitting a separate narrowly corrected R4 candidate only; it does not authorize R4 execution or transfer the parent’s request permission. R2/R3, receipts, payloads and the historical renderer/R8 functions remain frozen.

R2 remains frozen for audit, not retry: `/data/home/tmp/lumatv-f5-renderer-packet/renderer-entry-r2.py`, SHA256 `7fbb2ed738bb1a16e772240193bd49caf6440751569edecf8f5a21515d25f5c7`. Separate R3 is `/data/home/tmp/lumatv-f5-renderer-packet-r3/renderer-entry-r3.py`, SHA256 `e3f1642c10f513f53e0e05406af2cb3b8dad41b82a2c2578b18e87de2f42e666`; its frozen scope-receipt-r3.json SHA256 is `974eae34150180a0ddd01e2372f4b9d856d5b297b1246a67b12ad760ad3b2164`. R3 changes only the exact tools/lumatv pin d22a3ced→76310050. Payloads, guards, dependencies, callbacks and rollback behavior are unchanged; no additional accepted hashes.

Final reviewer `review-recognized-dispatch-763100` found no blocker in the exact e3f1642c entry’s single-pin diff, independent payload copies, reference and provenance. Actual local --inspect returned ok:true. This is a local correction review, not a full hardware/security review or execution approval. The frozen receipt retains its earlier review-requested wording; this handoff records the delivered final verdict without changing that receipt.

Dispatcher7631005064da542f26f644ae1b636597e729884c4288d996c027b60185f366cf matches the installed observation, preserved source and accepted wrapper-package.ipk SHA8b1aba0a629fab7413285249bf2768712f1e9e886471cd05d32d2641e5f55f1c, corroborated by `/data/home/tmp/lumatv-wake-install.ms6eh5iv/wrapper-package-verification.json`. Relevant compositor status/on initialization and transitive calls are unchanged; differences concern wake/boot paths. Pin the accepted installed artifact, not a version label or temporary trial payload: d22 was an earlier trial that failed and rolled back. The other five reference dependencies match the accepted package, but their live checks were not reached; full tree/startup guards remain execution-time requirements. Unobserved extra files remain refusals, not new accepted states.

Staging both archives plus extraction needs 222553876 bytes (212.24 MiB). Initial free `/tmp` must be at least 384 MiB; post-stage `/tmp` and `/var` require 128 MiB. Known temporary 60/120 OSD state is accepted before cutover with unchanged commit callbacks and canonical startup; candidate and rollback must settle Home at 60, with candidate auto/default60. Unrelated tree/flags/process/dispatch drift or unreadable state vetoes rollback rather than overwriting an uncertain state.

Existing display recovery restarts SM/WAM/IME/booster, returns Home, may close stale input/Netflix preload, and clears all temporary librdx reports, including reports arriving after the last check. Pre-existing regular reports are copied off-device and checked before disable; they are not restored to the TV. These effects belong in the owning Face ID plan. No standby/reboot, native-app/storage, panel/fr_rate, native video-path or wake-policy writes are included.

Marquee owns a separately reported Home hero art/text swap hitch; `FixHomeBannerHitch` owns its local investigation. The hidden-shell host proof neither diagnosed nor fixed it. Separate native-app authorization is not compositor/platform approval. Source and evidence checkpoints predate these coordination-only notes; compositor artifact `f5c864` remains the final built, reviewed artifact and is not installed.


Final Bazarr connection showed `https://bazarr.nateshome.net`, the saved key masked, Connected, Bazarr 1.6.2, Sonarr 4.0.20.3014 and Radarr 6.4.4.10685. No API key was read, logged or changed. Evidence includes `keyboard-bazarr-final-connection.png`, `keyboard-address-restored.png`, `keyboard-bazarr-key-two-bullets.png`, `keyboard-bazarr-key-one-bullet.png`, `keyboard-bazarr-key-reopened-empty.png`, `keyboard-lg-search-two-g.png`, `keyboard-lg-search-one-g.png` and sanitized key JSON files.

For Marquee, virtual Back hides the keyboard but leaves the edit active; app Back cancels it. Require IME null before reopening with OK, which otherwise commits the draft. API-key drafts reopen empty: a masked two-character draft, one Backspace, virtual Back and app Back reopened empty; empty Done does not write. Nonempty Done persists: never test it on changed real credentials. Normal keyboard navigation uses existing `ctl remote CODE tap`; `ctl key` targets the app and bypasses IME. Actual RIGHT moved focus 0→2 and g→h. LG Search ignored app Back/Home for closing its overlay; existing `closeByAppId` for `com.webos.app.voice` closed it. `own_hide` already emits input_panel_state 0 and intentionally leaves the field active; SDL dismissal is not an established defect. Parse control JSON stdout separately from the known wrong-ELF warning on stderr; never dump raw shell, IME surrounding text or API keys.


Wake root task is complete: activation `c413b8707ca44e47ac788a3296573221` passed cold Home invocation `b370dc321fda4bff9227a16b2d043d82`; the two-minute healthy window cleared naturally, the existing wake commit succeeded with enabled true and pending null, and postcommit cold invocation `6ecd5f05acbb47898f067be9aafbe2e2` also passed Home without a manual postboot Home launch. Six warm cases passed: `warm-home-wol`, `warm-livetv-wol`, `warm-hdmi2-wol`, `warm-home-remotekey`, `warm-livetv-remotekey`, and `warm-plex-wol` (Marquee, native legacy ID `com.beb.plxnative`). Each used real native standby for 25 seconds, fresh HA AVR-off evidence and isolated WOL or software powerOn with reason remoteKey; native bootd/LumaResumeApp, actual foreground and DISPLAY, closed CoverUI, persistent/live/settled compositor with zero failures, external_arc and fresh HA AVR-on/input were observed. Software remoteKey is not physical-button proof; the LiveTV screenshot was black and does not prove visible channel content. Evidence and screenshots: `/data/home/tmp/lumatv-wake-install.ms6eh5iv/`. Source publication remains on hold.

Keyboard acceptance passed on the actual TV without source changes or a build. Existing `lumatv keyboard luma` enabled the persistent `/var/lib/lumatv/.keyboard-luma` flag; Rust keyboard capability was already active. Marquee (`com.beb.plxnative`, its legacy ID) Bazarr address and API-key fields passed typing, Backspace, hide, cancel, reopen and Done; LG Search (`com.webos.app.voice`, `launchMode:vkb`) independently passed typing and Backspace. This is not an FPS or latency benchmark. Final `keyboard-final-state.json` and `keyboard-final-home.png` show TV Active, native Home, IME null and keyboard luma; own counts activations 7, shown 7, texts 6, keys 6, nav 110, failed 0. The compositor was persistent, live, mounted and settled with zero failures; wake enabled/pending null, external_arc and fresh Denon on TV input. TV and AVR were left on. Evidence: `/data/home/tmp/lumatv-wake-install.ms6eh5iv/`.

Separate CEC tests: sole HA `remote.turn_on` did not wake; sole Apple TV `remote.send_command(home)` woke Home standby to HDMI2 with actual native `hdmiCec` and AVR AppleTV/MPLAY on, without TV powerOn or a Home override. Native receiver MPLAY is the configured Apple TV, corroborated by fresh HA Apple TV state and prior r10/r11 logs; retain the original false raw/display-name comparison and `receiver-source-corroboration.json`. The direct CoverUI fallback chain passed from LiveTV: firstApp `{}`, secondApp `{}`, fallback absent ghost ID and finalFallback Home resulted in closed status and actual Home/DISPLAY; inventory confirmed ghost absent and Marquee (`com.beb.plxnative`) present. This does not prove a missing-saved-app wake. Physical Netflix Hotkey/OTT wake remains unaccepted: the historical Netflix log was copied from a prior boot and its stimulus is unknown, with no proven safe software equivalent. Native input/Hotkey unit contracts were reviewed, not accepted as hardware-button tests. Never write native intent files.


At 17:29 EDT, opening live tuner settings reportedly crashed Rust Home and left the TV on the old compositor. The trigger and resulting screen are owner-reported; the fault is not diagnosed. Rust Home was subsequently restored by the renderer installation below. Full stock-screen migration and the tuner-settings crash remain separate deferred backlog items.

Audio, bounded RAM/syslog logging and the custom keyboard were installed at 14:36 EDT. Wallpaper controls passed physical-TV acceptance at 16:24. The approved wake-maintenance batch subsequently installed compositor `6fe8baeae18aa1aa039a6fc6103cc1559214d44bfd55db378c31d27db7db7052`; it was live, persistent and settled before the tools-copy failure. UI `d4313791`, supervisor `3635ed0c`, helper `c70c9e6f` and capture `00999f22` are unchanged. The later accepted wake state is recorded above. Source publication remains on hold.

Specular 0.10→0.15 and Bloom 0.65→0.70 independently changed the frozen wallpaper picture. Each restoration returned the wallpaper-only crop `(60,150,1250,1000)` pixel-exactly to its baseline. The complete control values, including Motion On, were restored and the TV returned to unobstructed Home with eARC selected. Speed changed/restored through the TV controls earlier; speed-ratio rendering is host-tested, not a physical-TV timing measurement. The compositor is live, persistent and settled with zero failures.

The renderer previously discarded lighting controls at zero speed. It now retains those controls with motion disabled. A separate glyph-free-scene damage omission is also corrected; it is not established as the cause on Home. The actual compositor-output regression failed before and passed after; production Home wallpaper and Silk-report integration tests passed. Renderer unit tests remain unbuildable in the synchronized tree because its test-only upstream files are omitted.

Final wallpaper evidence: `/tmp/lumatv-wallpaper-fix-tkil2ncd/evidence-8dd46fb2/results.jsonl` and `/tmp/lumatv-historical-stage.TyUJ9M4D/ui-evidence-20261031-162401-ab4c9a31/`. The frozen batch `install-and-check.py` has SHA-256 `a7ce0ec42114aae845ac24e8438d10ea9cf174576ec539effb4a2e262773dbdc`; bundle `b9417dad810837e7811b912321f4aec839a2f9027af41bedb940c2a5dd15ebf1` differs from the previous bundle only in `bin/lumatv-compositor`. The successful verification run skipped installation. Grant `4dd9e715-6d4e-4ef7-a14b-95db671b8ce2` has one use remaining until 03:20 EST on November 1. Uploaded archive and individual captures were removed from TV RAM. Final free space was 881084 KiB in `/tmp` and 617968 KiB in `/var`; reports and images stay on Cody.

Three TV-only standby/wake cycles passed: Denon followed off/on without direct AVR power commands. Selecting Apple TV on the TV also selected Apple TV on the AVR after wake. HA timestamps are observations, not hardware latency measurements; three cycles do not establish perfect reliability. Evidence: deployment `power-hdmi-evidence.json`.

Physical Denon recovery passed with SIMPLINK disabled: the helper powered the AVR on and returned to eARC after a helper restart. The loopback unavailable-receiver case attempted wake, fell back to TV speakers while retaining saved eARC, stayed on speakers while the fixture remained off, and recovered eARC when it reported on. Audio, eARC, SIMPLINK, receiver address/port, volume and input were restored; formerly default receiver address/port are now explicit equivalent values. Evidence: `/data/home/tmp/lumatv-restore-20261030/audio-acceptance-recorded-dt4esdx5/events.jsonl`.

Logging forwards to `192.168.1.69:514` over UDP with a 1 MiB RAM limit. Actual kernel and app markers reached Unraid; accepted stdlog is covered, compressed rotations are not replayed. The last detailed readback reported zero source drops/gaps and 852 KiB RAM logs. Evidence: deployment `syslog-receipt.txt` and `final-installed-readback.jsonl`.

The actual Home Search keyboard passed entry, on-screen Backspace and Back. System > Logging displayed the destination, forwarding status and RAM cap; its custom address keyboard opened and cancelled without changing the destination. Evidence: deployment `ui-evidence-20261031-155857-e4f7cb8f/`. This proves shell keyboard interaction, not third-party app IME coverage or measured 120 FPS pacing.

Historically, wake destination was unresolved. Native `bootd.log` proves Home was correctly saved before standby, but stock `wakeOnLan` excludes full Home booting and selects the Last Input App, Live TV. The runtime native-policy trial failed its readiness/log/foreground check; recovery restored the stock policy path and original full-Home reason list. No full TV reboot or new wake/source acceptance sequence occurred. The failed native trial is not proof that the policy itself was rejected.

The native bootd binary and actual rules are captured at deployment `native-wake-sao1j7vh/`; binary SHA-256 is `e701cafc51ae7faba89452f1cdc1efb314c9fccf3e70eb404bdca3d17e5fbc27`. Stock Last App Booting handles only `cpuAbnormal` and reads `last_foreground_app_id.json:appId`, not the normal saved foreground `bootd_last_foreground_app_id.json:lastAppId`. The candidate subsequently installed clones the native Cover App action, retaining hotkey/OTT ordering and other explicit-destination exclusions; previous-app resume covers WOL, remote/local power, `micomPower` and `lastPowerOn`.

The installed Rust CoverUI replacement launches real apps with four fixed candidate slots, including a final Home fallback. Native wake has 37 local behavioral tests and real-CLI trial/mismatch recovery smoke. The earlier native trial proved policy loading, not destination selection: its log truncated Home to `com.webos.app.hom`. Source now terminates selector and shell-fallback output with a newline for LG’s final-byte-stripping reader. Both paths passed actual-TV CLI smoke through r8 without installation; temporary source was removed. Later persistent activation and destination acceptance are recorded above.

Retail `configd` accepts top-level `volatile:true`, but its loaded service merges volatile values before Factory values; Factory wins whole-key conflicts. Nonvolatile API writes update Factory. The trial removes only the two owned stock-valued Factory overrides after checking stock main-database fallback; recovery restores Factory first. Main defaults remain unchanged. Captured bootd constructor/getter confirm an absent path retains `/etc/palm/action-condition.json`.

Historical: TV BusyBox 1.35 rejects GNU `chmod --reference`; preserve permissions with `stat -c %a` and explicit octal `chmod`. This copy incompatibility was corrected in the maintenance packet. Its resumed execution, request `c92e8ad3-7370-4950-a86a-0337bebfb1af`, failed at `native-trial` and completed verified safe rollback. The original autostart and CLI hashes are restored (`5aa2f6fb9006a36e6590bfd6750c223ff65543b09fcea538c19369801661fc5c`, `c98f340da1f36fcc0ca94e17d708d32ae2c15ecee089e12ffc0c0580069f96d9`); installed `tools/wake.py` is absent. Inactive owned policy/snapshot files remain at `/mnt/lg/cmn_data/lumatv/wake`. The formerly absent config key now explicitly names `/etc/palm/action-condition.json`; the original reason list is restored.

Historical: Work is paused at the owner’s 18:12 EDT request. Final evidence is deployment `wake-maintenance-evidence/events.jsonl`, attempt `2ebcae5af8a74f948a60f1b0cbdbde1a`: `failure-safe-rollback-complete` follows healthy, persistent, settled compositor status with zero failures, a physical DISPLAY capture and `finish-saver-confirmed`. The capture is `attempt-2ebcae5af8a74f948a60f1b0cbdbde1a/display.png`. Home was visually observed before the saver was activated. TV remained Active; Denon was last observed on with eARC selected before the native trial. No AVR power/source commands or TV standby/reboot were issued by this run. Nothing is scheduled for this chat. Both maintenance approvals executed once; neither is pending.

Resumed diagnosis establishes that native `bootd` opens its log with `O_RDWR|O_CREAT|O_TRUNC` (`0x242`, captured ARM binary address `0x6b28a`). The old inode/size witness therefore rejects ordinary restart-time truncation. The saved failed trial did not preserve its individual predicates, so this is a confirmed verifier defect, not proof of which predicate failed that run.

The corrected witness reads at most the final 1 MiB and requires the latest `PERFORMANCE`-stamped `BOOTD_START` within the trial's monotonic-clock window before accepting both owned-policy load records. The captured logger uses `CLOCK_MONOTONIC`; this set reports no hardware timer. A different clock origin fails closed. The actual captured-log replay accepts a fresh truncated log and rejects the same log as stale. Trial failure records retain each check's successful observations and exceptions before rollback overwrites native logs.

The native-only diagnostic temporarily migrates only the exact reviewed inactive selector, runs one volatile trial, restores stock config and prior selector/markers, and verifies unchanged installed tools and healthy renderer. It performs no renderer installation, persistent activation, reboot, standby, input/app launch or saver change. The obsolete BusyBox-resume command remains invalid.

Earlier diagnostic `06d095e48d7f48719b781f07b54deb33` failed configuration readback before restart. The actual Factory database contained the stock path and five original reasons, shadowing the trial. Read-only state evidence is `/data/home/tmp/lumatv-wake-readonly-2odth4qv/`. Its leftover RAM directory contained only a 20404-byte Python bytecode file; that file and the empty directories are removed. New diagnostic imports disable bytecode writes.

Corrected diagnostic `234ed66a71784b0e8c2133fbb39bebd8` passed on the TV: both owned-policy load witnesses were true and foreground remained Home. Stock settings, original selector/markers and original tools were restored; renderer remained healthy, persistent and settled with zero failures. Evidence: `/data/home/tmp/lumatv-wake-layer-trial.m8iisQ/wake-maintenance-evidence/`. The earlier frozen packet is unchanged.

The owner resumed the wake fix and explicitly prohibited further HomeLabber access/approval requests. HomeLabber is not used. Previously successful testing, deployment and recovery paths are required; no further wrappers or replacement frameworks. Both instructions are saved in global memory. The original 86-task inventory remains intact; one completed learning-record item, six render-first UI items and the immediate keyboard replacement bring the total to 94 (39 complete, 0 open, 55 blocked). No source publication is authorized.

Historical: Activation `6928bb03053940598f3ed1c93054cde3` failed the snapshot-start policy witness. Stock configuration was restored before a six-second bootd restart timeout; later reads proved active/running, success and no pending job. The existing `wake off` then succeeded, with stock config and no pending/trial markers confirmed. The existing backup restore returned the original autostart/CLI hashes and removed installed `tools/wake.py`; renderer remains persistent, settled and healthy with zero failures. The newer inactive selector, failed report and migration backup remain preserved because exact marker restoration rejects the historical timeout error. Do not replay activation or bypass that check.

Current source serializes prepare/reload, existing landing/apply and finalize with invocation/activation binding and scoped restoration after owned input teardown. It accepts LG’s padded early-start timestamps and normalizes only corroborated native Input App inputcommon wrappers to the matching input. All 61 wake tests, both shell syntax checks and captured-log delivery/selection smoke passed. Independent native review cleared the wrapper/action-pairing contract after missing-request boundaries were fixed; captured-log replay is not TV acceptance.

The TV has reviewed source `cfc2c1aac8c33654051184c758406980767ee5e0a3cb828ccef244b08656f233`, package SHA256 `8b1aba0a629fab7413285249bf2768712f1e9e886471cd05d32d2641e5f55f1c`. All 151 QML files compiled; three installed tools/helper/408-file compositor tree matched and apply took 16 seconds. Fresh Home activation `c413b8707ca44e47ac788a3296573221` passed runtime trial AND actual cold startup, invocation `b370dc321fda4bff9227a16b2d043d82`: both loaders, native readiness, destination and original scenario accepted, actual Home DISPLAY captured with no manual postboot Home launch. The existing two-minute supervisor healthy window then cleared, all persistent/live/verified/settled checks passed with zero failures and boot-ok marker absent. Existing wake commit succeeded; status enabled, pending null. A fresh post-setup cold test is running with prior invocation reports explicitly ignored; standby/intent/receiver/fallback acceptance still remains.

Historical inactive directories are preserved at `/mnt/lg/cmn_data/lumatv/wake-archive-46a404c6723042deb67505e53c1ec217`, `/mnt/lg/cmn_data/lumatv/wake-archive-4c6ad6ee0f2d49dfa2b1885c33afe751` and `/mnt/lg/cmn_data/lumatv/wake-archive-437a8319ad91488d9ac0ee48926b1d67`. The last preserves the disarmed failed activation7ad report and B51 selector; all files were checked before/after atomic rename under both locks with stock effective/Factory settings and no bootd job. Current evidence and exact packages are private under `/data/home/tmp/lumatv-wake-install.ms6eh5iv/`; full pre-update `installed-package-and-state.tgz` remains recovery evidence, not permission to overwrite mutable live state.

Verified constraints, evidence links and unresolved startup questions are recorded in [wake-learnings.md](research/wake-learnings.md). Append dated findings there; distinguish observation from inference and update this current-state section separately. Later new-policy acceptance and its limits are recorded above. A stock-policy HDMI-CEC wake preserved HDMI2/Apple TV despite saved Home and stale firstAppId Home; its native log and DISPLAY capture are in the learning record. Reuse the existing scripts and documented 25-second standby baseline. The owner waived the panel-refresh wait at 19:30 EDT for this work only. Preserve unowned `rustui/ui/src/system/saver/model.rs`; no commit, push, tag or release under the source-publication hold.

The compact toast and audio glyph changes are source-implemented and host-native tested; TV installation and acceptance remain pending (current maintenance state above).

The owner reported LG’s old keyboard in Marquee’s Bazarr address/API-key entry. The existing Rust keyboard passed both fields and LG Search; see [keyboard-result.md](research/keyboard-result.md). The original broader keyboard task is complete; actual visual remote input was accepted, without an FPS benchmark.

TV verification reuses `compositor/tools/tv-gate.sh`, the October 29 r19/r19w Rust controls/capture helpers and the Round 8 receiver baseline. Full gates also change sessions, refresh and final power state; select relevant operations. Read control JSON with stdout/stderr separated because the TV loader emits a preload warning. Home Search is focus 103, gear 102; key code 217 is only a test fixture. Wallpaper rows clamp rather than wrap: navigate toward the actual target index.

The supervisor deliberately keeps its `running` marker for the first 120 healthy seconds. A fresh successful installation can therefore report live, persistent, zero failures and `unsettled:true`; wait for settling before final acceptance rather than reinstalling. Preserve durable Cody-side results when MCP times out before its server command finishes; never repeat an unknown action. Cody’s Paramiko 5.1.0 lives in the persistent Python user site under `/data/home/.local/lib/python3.11/site-packages`; container replacement does not guarantee system-site packages survive.

## Earlier snapshot (LumaTV, 2026-10-30 EDT)

- The TV runs forge main (round 27 in progress); LumaTV's compositor is live persistently,
  LG's as the automatic fallback. Rust kinds are off by default.
- Camera pop-ups use SUB0 (the second video window) over apps and the CPU texture over
  Home. `popups.on` is OFF after an unexplained reboot during the camera full view over
  YouTube (round 26); turn it on only once that is explained.
- 120 Hz frame work: Frames120b, `docs/research/frames-120-result.md`.
- lumashow-ha 0.3.0 and LumaShow v1-20261030a are released; HA's LumaShow 0.3.0 runs with
  48 entities shared to LumaTV.
- All screens move to the 64-bit Rust shell; no new QML. Home, quick panel, picker, drawer,
  Cameras and part of Settings are opt-in. Remaining Settings and system surfaces are in
  progress. QML retires per kind only after two device parity passes. Recovery points are
  `rust-home-result.md`, `rust-panels-result.md`, `rust-settings-result.md`,
  `rust-cameras-result.md` and `system-layer-result.md` under `docs/research/`.
- The saver gains a dim analog clock, date, weather, notices and plugin items. The helper
  rules and camera-over-saver fix are implemented; surfaces and device checks are separate
  work. HA couch-occupancy wake is parked. Scrypted replaces HA cameras; bridge installation
  and pairing remain human actions (`scrypted-cameras-design.md`).
- Privacy is addressed on the TV, not by router blocks. The early hook stubs programs
  before masking units; the boot timeline must establish whether it beats LG's starts
  (`privacy-menu-result.md`). No data deletion or system-image changes are authorised.
- OSD0_1 held writes but did not latch its header or show an extra layer under LG's AFBC
  path. The linear case remains open; evidence is in `compositor/osd01-probe-2026-10-29/`.
  `display-chip-direct.md` ranks hardware work; `tools/regdecode.py` decodes captures.
  Host policy tests do not establish working cursor, AFBC or extra video windows on the TV.
- Interrupted work has snapshots and ownership notes at
  `/data/home/tmp/lumatv-recovery-2026-10-29/RESUME.md`. Read that and the live worker roster
  before resuming: replacements may already own the original worktrees. Preserve unfinished
  files. Rate limits and an exhausted API balance are separate failure modes.
- At most 12 helpers and one deep-task worker; no spawning by helpers. Only the verified
  human gate permits protected actions. No raw root infrastructure commands, secret reads,
  network changes, data deletion or protected installs outside that gate. A changed installer
  script is not covered by an earlier standing approval.
- Hourly check-ins and a 06:05 EDT recovery check are scheduled. Conservative defaults resolve
  routine engineering choices. Marquee remains parked until the Rust screens are complete.

## Earlier snapshot (LumaTV, 2026-10-26 19:05 PDT)

- Source of truth: `docs/PLAN.md` (phases, gates, decisions), `docs/SURFACES.md`
  (inventory), each `docs/research/*-result.md` (its worker's recovery point). An
  implemented file is not proof that its feature passed on the TV.
- TV installs: every LumaTV install on the set goes through Nitin's Face ID
  (HomeLabber `run_command` on beastnas running the installer in the Cody container,
  approved on his phone). A yes in chat does not count (PLAN, Decided). A request that
  expires pauses HomeLabber approvals until Nitin resumes them.
- Helpers: at most 12 at once; briefs forbid spawning. One TV owner at a time,
  deploying from a clean worktree; the compile gate (`tests/qmlhost/compile_all.py`)
  runs before every package or hand deploy. Helpers commit from their own worktrees.
- Installs: HomeLabber standing grant on `sh /mnt/nvme/appdata/cody/home/tmp/lumatv-install/tv-install.sh`
  (installs whatever `/data/home/tmp/lumatv-next` points at; one Face ID per 12 h).
- On the set at 11:00 PDT (10-28): package a1555df (round 14) on **LG's compositor**:
  YouTube (Cobalt) and Plex (plxnative) SIGSEGV under LumaTV's compositor (LG's SDL patch
  calls the webOS seat proxy, which is NULL; evidence `docs/research/compositor/slot-2026-10-28-r14/appcompat/`),
  so persistent go-live is paused until AppCompat's fix passes with app launches in the gate.
  Always Ready on (Nitin). On: `inputcommon`, `voice`, `store`, `remote.quickAccess`,
  `remote.quickPanelEdit`, keys restyle. Passed under LumaTV's compositor and waiting for
  go-live: keyboard luma, app switcher, transitions, overlays, OLED care orbit, capture 1-5.
  Video wallpaper fails (black margin, darker grade); 120 Hz holds idle but not the slides.
  venc's next TV probe needs Nitin's OK (the M2M node wedged the kernel once).
- Done 2026-10-26: compositor gate 9 (every safety check passes, frame timing fails:
  `compositor-gate9-result.md`); compositor step 1, the remote's keys and the keyboard
  under LumaTV's compositor, passed on the set (`compositor-step1-result.md`); quick
  panel and picker round 16 (`shell-host-result.md`): over Netflix and HDMI every panel
  opens in 146-159 ms, over Home p90 2.42/2.54 ms.
- Open, in order (also the todo list):
  1. Installed 3036de9 through Face ID (2026-10-26 23:28 EDT, during Netflix, which kept
     playing): c496611's still mute mark, the Zigbee2MQTT OTA guard, `revert` removing
     `vt_devmode`. Not yet re-measured: the one late frame per panel opening over Home.
  2. Light sync: the Zigbee2MQTT OTA guard and back-off are built (4dd5a5b, offline);
     `vt_devmode` is on for good (Nitin, 2026-10-26). There is no Hue light by the TV:
     Nitin picks which lights follow the picture; WLED strip not set up (PLAN, Ambient
     light, Status).
  3. TV checks: Live TV restyle, Settings look-only walk, frame-rate blink with Nitin
     watching.
  4. Parked by Nitin: compositor frame timing and moving Home and the panels to
     LumaTV's compositor; Music Assistant.
  5. Nitin's steps: GFN sign-in, HA token and plugin enable, Bluetooth proxy link, LG
     store check, leak sensor OTA retry, Denon OSD off, Apple TV CEC off.
- Netflix tvq-pb-101 came from an input app left holding the audio decoder port;
  restarts end the input apps first, `lumatv inputs status` shows a held port, and gate.py
  closes the HDMI app it opens.
- Backups of uncommitted work: `/data/home/lumatv-backups/wip-*`.

Written so any model can continue cold. The plan is `docs/PLAN.md` (Status,
Phases, Decided); this file holds the proven mechanics.

- State: the build is under way (PLAN.md track C and the surfaces). Proven on
  the set and in the repository:
  - The rename to LumaTV (`docs/research/rename-result.md`), the Home stub
    (`docs/research/homestub-result.md`), the performance work of phase 1
    (`docs/research/perf/summary-2026-10-24-phase1.txt`).
  - Surfaces phase 1 (`docs/research/surfaces-p1-result.md`): fail-open key
    filter, OK on release, the focus rule, wallpaper tint, one token source,
    Manrope, the component kit.
  - Surfaces phase 2 (`docs/research/surfaces-p2-result.md`, which has its own
    Resume here): the startup warm-up, the per-surface frame gate and the
    startup A/B in `docs/research/perf`, the offline QML host
    (`tests/qmlhost`), Home's weather and news from the native helper, the
    helper's start and stop in the tool, the preload trim, the boot and
    power-off logo windows, `lumatv surfaces` (the registry of every switch and
    its way back) and the notification view (`lumatv notifications on|off`: LG's
    tree copied on the set and patched there with LumaTV's own toast laid over
    it, nothing of LG's shipped; `tests/qmlhost/notify.py` runs LG's real view
    offline). LumaTV's Settings (`Settings.qml`, `settings/`: Home & look and AI
    access pages) is a layer of Home opened from the gear's popover, and the AI
    prompt (`AiPrompt.qml`) draws the helper's `ai.prompt` over Home; both are
    tested offline against a fake helper (`tests/qmlhost/fakehelper.py`, which
    models `/v1/ai`) and have not run on the set. The set has run the warm-up and
    the Home gate (slot 1); that note's Log has the numbers.
  - The native helper (`helper/`, `docs/research/native-helper-result.md`):
    proven on the set (smoke test 35 of 35; AI-access smoke 42 of 42, which skips
    the two checks that touch the TV and the receiver). The plugin broker
    (LumaShow's plugin API level 1) is built and host-tested, not yet run on the
    set. Its API is on `127.0.0.1:18731`; files under `/var/lib/lumatv`:
    `helper.lock`, `helper.json` (optional), `cache/weather.json`
    and `news.json`, `settings/<owner>.json`, `bin/lumatv-helper` (the staged copy
    the tool runs). Stop it with `lumatv helper stop` or `lumatv-helper stop
    --brand <app dir>/brand.json`; if TLS misbehaves set `"fetch":
    {"backend":"curl"}` in `helper.json`.
  - 64-bit drawing (`gfx64/`, `docs/research/gfx64-result.md`): heap shim,
    launcher, pinned blob fetch; smoke run on the set 60.63 fps over idle Home.
    The Rockchip blob bundle is fetched by `gfx64/fetch-blob.sh` (about 37 MB)
    and never committed; an ipk that ships it must run that at build time.
  - LumaTV's own compositor (`compositor/`, `docs/research/compositor-c2-result.md`):
    C2 passed on the set; C3 and C4 built offline, first window and bridge dry
    run on the set. The tool owns the enable path now (`tools/compositor.sh`,
    `lumatv compositor on|off|status`, `lumatv compositor-boot` in the boot
    worker): the bundle itself is put in `/var/lib/lumatv/compositor` by
    `compositor/tools/tv-cutover.sh install` until it ships in the ipk. LG's
    compositor is the fallback on any failure; `lumatv revert` unmounts and
    forgets the flag. Fragility: after LG's compositor was away, `webapp-mgr`
    can be left `failed` and the web Home stub cannot launch (black panel):
    `systemctl reset-failed webapp-mgr; systemctl start webapp-mgr`, then
    launch `com.webos.app.home` (`tools/tv-recover-home.sh` does it, and
    holds `/tmp/lumatv-recover.lock` while it runs; the tool never restarts the
    compositor's unit while that exists).
  - Hardware census (`docs/research/hardware-census.md`), the top five by benefit
    over risk, none run yet and none needing a kernel module: 1 the video tap and
    picture histogram (`libvtcapture`, for ambient light), 2 the TV's own audio
    mix (`hw:1,2`, `hw:1,3`), 3 the hardware JPEG block, 4 hardware video decode
    for a video-plane wallpaper, 5 Bluetooth LE through LG's `bluetooth2` service
    (PLAN.md, Hardware census). LumaShow lessons:
    `docs/research/lumashow-lessons.md` (nice -19 on surface-manager is LG's own,
    nothing to adopt).
  - Declutter (`tools/declutter.sh`, `docs/research/declutter-result.md`): the
    `lean` profile is on and persisted on the set (uploaders, ads, push,
    settings, apps, voice, connectivity, share, misc; `ai`, `livetv` and `cast`
    off). Rebooted clean at 04:08 and checked at 05:15: Netflix, YouTube,
    PlxNative, Apple TV (about 20 s), Crunchyroll and Prime Video launch;
    GeForce NOW, a web app, opens the browser as before; the receiver is
    connected on HDMI 2 with sound on `external_arc`; Home Assistant sees the TV.
- Nitin's decisions of 2026-10-25 (also in PLAN.md Decided): the approved
  mockups in `docs/mocks` are the design, Settings layout included; LumaTV's
  compositor goes live as soon as it passes the C4 gate, LG's staying as the
  automatic fallback; LG's telemetry, ads, promotion and app-push services are
  removed entirely and webOS is trimmed to essentials through two reversible
  profiles, `ads` and `lean` (`docs/research/declutter-result.md`); LG's power-on and
  power-off logos are replaced by LumaTV's, three options each in
  `docs/mocks/logo`, option 1 the default; Prime Video stays unless an LG
  surface clearly pushes it. `lumatv preload on` keeps Netflix and Prime Video
  warm and drops YouTube, LG Channels and the browser from the list; the A/B on
  the set (slot 2) showed no gain, since it closes nothing that runs, so it is
  off until a cold boot shows one.
- Remote tests: done 2026-10-24 for Netflix 4K Dolby Vision playback (X4
  pass 3, contiguous-buffer hold) and the SSAP key device; results in
  PLAN.md. Still open: X4 during PlxNative playback
  (`docs/research/arch/x4/x4-monitor.sh`, `x4-analyse.py`); the histogram
  probe (its ABI was recovered offline, commit dd3c57a). Mute
  the receiver first (`media_player.living_room_avr`) and restore it after.
  Netflix deep link for the 4K Dolby Vision test film: launch `netflix` with
  `contentTarget` `m=https://www.netflix.com/watch/80141336&source_type=4`,
  then ENTER. Protected video captures black; the tests record compositor
  behaviour. During Dolby Vision playback Picture Mode reads `dolbyHdrCinema`;
  it returns to `filmMaker` on Home.
- Tests that need the owner: PIN prompt (a lock is a security setting he
  sets), pointer cost (Magic Remote moved by hand), CEC keys from other
  remotes, receiver volume drift.
- Set rules: confirm it is idle first (`getPowerState`,
  `getForegroundAppInfo`); Picture Mode stays `filmMaker`; never restart
  SAM; write only under `/var/lib/lumatv`, `/tmp`, configd, bind mounts
  and `/var/systemd/system/env`; revert every experiment; leave it in
  Active Standby unless the owner is about to watch; no DRM bypass. Slots on
  the set are asked of the main agent and answered "go <name>".
- Tests: `python3 -m unittest discover -s tests -p 'test_*.py'` (101, about
  55 s; the ones that start the offline QML host need PyQt5 and an X display,
  `tests/xdisplay.py` starts Xvfb itself) and `TZ=America/New_York bun test
  tests/` (36). The frame gate on the set: `python3 docs/research/perf/gate.py`
  (every number and rule is in its docstring); startup and preload A/B:
  `startup.py`, `preload_ab.py` beside it.
- Working style: one step at a time, commit and push after each
  (`git push -q forge main`), results written to files with their own
  "Resume here" note, so a model switch mid-task loses nothing.

## The rule that must not be broken

https://rootmy.tv/warning — **never write to the kernel, rootfs or tvservice
partitions.** A set bricked that way is not recoverable in software.

Everything this project does stays inside that boundary, deliberately:

- Only bind mounts and files under `/var` (writable ext4) and
  `/media/developer`. Never a raw write to a block device.
- The single exception is `snapshot-boot-manager --remove`, which clears the
  hibernation image on `mmcblk0p54`. That is LG's own tool on its own
  scratch partition, the kernel rebuilds the image on the next boot, and the
  worst case is one slow cold boot. It is not a firmware partition.
- `/usr`, `/etc`, `/lib` and `/mnt` are read-only overlays with lowerdir only
  and cannot be written even as root, which is why the mod shadows the
  compositor module and bind-mounts over Home's assets instead of editing
  them in place.
- No firmware flashing, no `dd` to `mmcblk0*`, no epk handling.

If a future change needs a partition write, stop and reconsider the design.

## The set

- LG OLED65C4PUA, model code `o22n2`, webOS 10.2.1, firmware 33.22.52, MediaTek
  (`chip=O22A3`), 2 GB RAM, armv7 userspace (`GLIBC_2.28`).
- Rooted with Homebrew Channel. SSH root login via Homebrew Channel's sshd; no
  passwordless sudo, the login is root. `luna-send` from a non-PTY SSH exec
  hangs — allocate a PTY. `journalctl` hangs — read `/var/log/messages`
  (monotonic timestamps in brackets), which rotates within minutes.
- A plain `reboot` returns powered on and is safe to drive over SSH. The luna
  `machineReboot` drops to standby and does not power back on. Wake-on-LAN
  works with `wolwowlOnOff` on (built-in LAN port), so a set in standby or
  fully off can be woken with a magic packet.
- `/sys/power/mode` reads `resume` on a normal boot and `making` on a boot
  that rebuilds the hibernation image.
- Screen capture: `luna://com.webos.service.capture/executeOneShot` with
  `{"path":"/tmp/x.png","method":"DISPLAY","format":"PNG","width":960,"height":540}`,
  then sftp the file. A blank panel returns ~835 bytes at 320x180.

### Developer-app filesystem and maintenance

The established deployment entry is `/data/home/tmp/lumatv-install/tv-install.sh`: app install, `tv-first-light.sh deploy`, then `cutover install`. The earlier installer uses separate SSH connections per command and a dedicated SFTP connection per transfer; native control commands use a PTY. Installed Rust binary hashes are recorded in `docs/research/compositor/slot-2026-10-29-r19w/log.txt`. Reuse this transport before adding another deployment mechanism. Full historical `apply` and cutover scripts also change unrelated app state and restart the display, so selective updates must retain the current artifact scope and private configuration.

On the reference set, `/media/developer/apps/usr/palm/applications/org.nphil.lumatv` and its developer-app ancestors through `/media/developer` are root-owned mode0777 directories. Existing public app files can also be mode0777. The approved maintenance packet must pin the inspected ancestry identities and retain no-follow checks; this layout is not a reason to relax private `/var/lib/lumatv` or RAM-workspace permissions, or to change directory modes globally. Device and inode numbers must come from current inspection, not a previous run.

The established full-package and Rust-bundle installation remains the deployment path. The experimental combined-maintenance runtime validator is not an installation prerequisite. Preserve user-facing configuration through the existing migrations, retain rollback copies and storage checks, and verify installed hashes and running services; a wrapper exit code alone does not prove installation.

Normal work is allowed while the TV is in use; a screensaver is not a maintenance prerequisite. OLED idle protection and state-dependent screensaver tests are separate. Display interruptions require owner coordination. Installation while watching permits an agreed compositor interruption, not deliberate TV or AVR standby; physical power-cycle acceptance stays separate.

Large Python maintenance programs travel over bounded SSH stdin with a fixed command under1KiB and data chunks at most16KiB. Dropbear documents a32KiB default receive-payload limit; the former quoted maintenance request was49,986bytes and reproduced a connection reset against that limit. The TV-specific reset cause remains unconfirmed. Native Luna commands retain the existing PTY transport. The current install-while-watching scope permits a compositor interruption but no deliberate final TV or AVR standby; physical power-cycle acceptance stays separate.

`surface-manager-daemon.service` starts `/usr/bin/surface-manager.sh`. Maintenance owns the verified unit and its complete existing cgroup, with process-start and executable continuity checks; child names alone do not establish ownership. An existing bind-mounted `/usr/bin/surface-manager` can retain an unlinked executable inode. Any zero-link read exception is restricted to that canonical path with matching mount, inode and content evidence; other regular files retain the single-link requirement.

## What the mod is

Two halves, one owner each.

- Compositor: a full shadow copy of the `WebOSCompositor` QML module (318
  files) at `/var/lib/lumaglass/qml`, with `views/fullscreen/
  StarfishFullscreenContainer.qml` swapped for stock-plus-one-`Loader` and a
  `lumaglass/` directory added beside it (LumaHome.qml, Glass, StatusBar,
  Widget, Dock, Tile, the widgets, pre-rendered icons). `surface-manager-
  daemon.service` has `EnvironmentFile=-/var/systemd/system/env/surface-
  manager.env`; the mod writes `QML2_IMPORT_PATH=/var/lib/lumaglass/qml:/usr/
  lib/qt5/qml` there. `/usr` is a lowerdir-only overlay and can never be
  written. The Loader instantiates LumaHome above the Home surface while
  Home is the container's app; the stock Flutter Home stays resident and
  unseen underneath, or the web stub that `homestub on` puts in its place (see
  "The Home stub").
- Home: `mount --bind /var/lib/lumaglass/assets` over
  `/usr/palm/applications/com.webos.app.home/data/flutter_assets/assets`
  (decluttered `home.xml`, strings, blank hero banners), then relaunch Home.
  A bind does not survive a reboot.

Input: the compositor's `KeyFilter` sends remote keys straight to the focused
Wayland window, so a QML item never sees them through QtQuick focus. The
stock `StarfishKeyFilter.qml` builds its handler chain from the configd list
`com.webos.surfacemanager.keyFilters` (`[{file, handler}]`, loaded through
`StarfishKeyFilterLoader.qml` + `Qt.include`, re-read live on change). The
tool appends `{file: /var/lib/lumaglass/keyfilter/lumaglass.js, handler:
handleLumaHome}` at apply and boot-bind and removes it at revert. That script
runs inside the compositor's QML engine, instantiates `LumaKeyBridge.qml` from
the module and dispatches through the `LumaBus.js` pragma-library instance
LumaHome registered with; it accepts a key only while Home is the active
surface and LumaHome consumed it, everything else falls through to LG's
chain. Pointer input is ordinary QtQuick mouse events (LumaHome sits above
the surface item and swallows what no card or tile takes).

Rendering: one `GaussianBlur` + `HueSaturation` of the wallpaper at half
resolution, baked once into a `ShaderEffectSource`; every card, tile and the
status bar is a single `ShaderEffect` quad that samples that texture at its
own screen rect and draws tint, inset edge, sheen, rim and drop shadow from a
rounded-rect signed distance. No layers, no per-frame effects; focus is a
uniform plus a transform. Text is `NativeRendering` on integer positions and
never inside a scaled item (the glass under it scales, the content does not).
Icons are PNGs rendered by `generators/gen-icons.py` at display size (no
SVG plugin on the set).

Frame budget, measured with `focusMs: 5000` and the per-second `[FPSLOG]`
counter (middle seconds are exact): the set is fill-rate bound. Dock alone
60; each widget card's glass quad costs ~2 fps until the whole layout sat at
50, and a two-read live wallpaper took 10 more. What brought it back to 60:
shadow-only early return outside the card/tile rect, margins trimmed to the
shadow reach, mediump colour math, scrim folded into the wallpaper pass, the
covered stock Home surface at opacity 0, and the wallpaper warp moved into
the vertex shader on a GridMesh. Every new full-screen or card-sized quad
must be re-measured this way. Measured: idle 0 frames; the analog second hand's
160 ms tick renders ~10 frames/s; a 150 ms focus change renders 9 frames,
i.e. 60 fps.

Theme: `/var/lib/lumatv/theme/` (`theme.json`, `layout.json`, assets) polled
every 2 s and applied live. The files there hold only what the owner changed:
LumaHome merges them over the shipped `payload/theme` files, which `stage_luma`
stages beside the QML as `theme.default.json` and `layout.default.json`
(objects merge key by key, arrays and scalars replace), and `lumatv apply` runs
`tools/theme.py minimize` on them so what was never changed follows an update.
`theme.json` is the one token source (colour roles of both materials in
Lucent's names, type roles, radii, spacing, focus, states, motion, font);
`tools/tokens.py` resolves it for the web CSS (`theme.css` in the web apps'
overlay), for the settings-sheet palette Quick Settings is patched with, and
for `theme/Tokens.js`, which QML in other processes imports by file URL. The
compositor's QML reads it through `kit/Lu.qml`. `layout.grid.rows` is a count
or an array of pixel heights; the shipped layout pins the mock's 222/238/392.

Key codes: the remote's Back arrives as evdev KEY_PREVIOUS (412), not
KEY_BACK (158); injecting 158 does nothing on Home. Qt 5.12's QML
XMLHttpRequest can PUT to file://, which is how the Home popovers save
theme.json (the compositor is not allowed to call Homebrew's exec service).
It goes through the network access manager's queue, though: PUTs of the Home
stub's heartbeat twice landed 5 s late while the timer ticked on time. Where
timing matters LG's own `TextFile` (`import TextFile 1.0`; `name` as a
`file:///` URL, `exists`, `read()`, `write(text)`, all synchronous) is used
instead, as in the stub's heartbeat, mode, escape and confirm files.

Luna from the layer: `Service { appId: LS.appId }` (the compositor's own
identity; a made-up appId gets no reply, silently). Account data:
`accountmanager/getLoginUserData {serviceName:"LGE", subscribe:true}`
(`profileNick`, `iconNick`, `profileBg`, `id`). Launch-point order:
`homelaunchpoints/listLaunchPoints` (subscribe) carries `unmovable`;
`moveLaunchPoint {launchPointId, position}` writes it.

Mini apps: LumaHome's `openMini(spec, fromRect)` grows `MiniFrame.qml` (one
Glass quad) from a card to the centred frame; `kind: "web"` launches
`org.nphil.lumaglass.frame` (appinfo `defaultWindowType: "overlay"`,
`transparent: true`, `visible: false`) with `{url, title, source, ago, mode,
light, rect}`; the app positions its pane at `rect` and leaves the rest clear.
WAM honours `defaultWindowType` from appinfo; overlay surfaces are accepted by
StarfishOverlayView and the compositor's own `handleSystemKeys` closes them on
Back. LumaHome subscribes to `applicationManager/running` to see the app
appear (spinner off) and disappear (frame closes). The app reaches the root
service through `PalmServiceBridge` (`window.webOS` is not present in a WAM
app without the webOS.js library); fonts must live inside the app directory
(file:// access to other directories is blocked). `kind: "qml"` content goes
in `MiniFrame.contentSlot` for native mini apps (weather, HA, calendar).
`appInstallService/dev/install {id, ipkUrl, subscribe}` installs a local ipk
on the rooted set; the frame ipk is built by `tools/build-ipk.sh` into
`payload/frame/` and installed by `install_frame_app` at apply.

Not built yet: widget rearrange/resize (hold on a card, move/snap on the
grid with animated repositioning, span/rows changes written back to
layout.json). The dock's move mode is the pattern to extend: pick up on
hold, ListModel.move so existing delegates animate, persist on drop.

State lives in `/var/lib/lumaglass/`; the CLI is `tools/lumaglass`, the boot
worker is `tools/autostart.sh`. `status` is the source of truth for what is
live.

## Boot: the proven mechanism

The set does not cold-boot from standby. `/proc/cmdline` carries
`snapshot resume=/dev/mmcblk0p54`, boot status reports
`snapshot-resume-done: true`, and the compositor restored from that image
carries the pid and start time it had when the image was made. A "first
start" of the compositor is therefore a memory restore, and systemd
timestamps read on a resumed boot are values baked into the image, not this
boot's.

On a genuine cold boot (`mode=making`), measured:

| event | monotonic |
| :--- | ---: |
| `mount-dynamic-partition.service` | 1.07–1.32 s |
| `ls-hubd` ExecMainStart | 1.32 s |
| `var.mount` (p58 on /var) active | 1.98 s |
| `surface-manager-daemon` ExecMainStart | 2.63 s |
| `sam.service` | 5.28 s |
| `mount-readwrite.service` active | 10.8–13.1 s |
| `kdump.service` ExecMainStart | 12.1–14.3 s |
| image capture (making boot) | ~15 s |
| Home first paint | ~12–18 s |
| Homebrew Channel `init.d` run-parts | ~33 s |

The compositor's first start can never load the modded QML, and the reason is
the filesystem, not ordering. Until `mount-readwrite.service` relocates it,
`/var` does not show the writable ext4 subtree, so `/var/systemd/system/env`
is not a path that exists yet; the daemon's optional `EnvironmentFile` read at
2.63 s is a silent no-op. Proof:

- The env file's atime, set to 2020 before a cold boot, was untouched after it.
- Marker variables planted in `ls-hubd.env`, `configd.env`, `memchute.env`,
  `tvpowerd.env`, `bootd.env` and `sam.env` were absent from every one of
  those processes' `/proc/<pid>/environ`. LG's own env files are inert that
  early too.
- `/var` is a subtree mount (`mountinfo` root `/var` on p58).
  `/var/systemd/system/env/surface-manager.env` and
  `/mnt/lg/cmn_data/var/systemd/system/env/surface-manager.env` are the same
  inode; `/mnt/lg/cmn_data/systemd` does not exist. A copy staged at p58's
  root was not read either, so the early `/var` is the firmware overlay
  (which holds only `lib`), not any view of p58.

Consequences: one compositor restart per boot is structural, ~13 s is the
floor for anything a root mod can do, and every restart after ~13 s picks the
env file up reliably.

### The early hook

Homebrew Channel's run-parts fires at ~33 s, after Home has painted, which
produced the stock-Home-then-blink-then-mod sequence. The mod now triggers
from `kdump.service`: it starts at 12–14 s, reads
`/var/systemd/system/env/kdump.env`, and its script's first act is a bare
`grep`. `persist on` writes `PATH=/var/lib/lumaglass/earlybin:...` into that
env file and a shim named `grep` into `earlybin` that starts the worker once
per boot and then `exec /bin/grep "$@"`. On a set without `crashkernel` on
the kernel command line the script is a no-op that exits 0, and the unit is
`Restart=no`. The shim uses absolute paths throughout (a bare `grep` inside
it would re-enter itself) and launches the worker with a plain PATH. The late
hook stands down when `/tmp/.lumaglass-worker` names a live pid or the boot
completed.

The worker never lets the wake preparation decide whether LumaTV starts. `wake boot-check prepare` only
chooses the app to land on; when it fails (it rolls itself back) the compositor is activated with no
landing. Its `systemctl daemon-reload` is cut off at 6 s and ran past that in the power-loss cold boot of
2026-11-03 20:38, which stopped the worker before activation and left the set on LG's compositor with
LumaTV's mounted. A standby activation that fails because the set was switched on meanwhile gets one more
pass, as an active boot. A failed preparation leaves the wake policy off (`wake status`: `off`, with
`failure.json` kept) until it is staged again.

### Readiness

`systemctl is-active`, the Home process, `NL_HOME_SHOWN` and
`getForegroundAppInfo` all go true ~8 s before anything is composited. The
only honest gate is the panel: `executeOneShot` at 320x180 returns 835 bytes
while blank and >79000 once Home is up. Measured after a restart: content at
+12 s, and asking for Home at +4 s does not delay it. The old sequence slept
14 s before launching Home and 8 s after; both sleeps are gone. The gate is
bounded at 30 s, and on the boot path a timeout is not an error (a boot into
standby never presents).

### Result

Wake from cold, frame-captured every 2 s (`evidence/boot/`): live TV at 12 s
(the image's restored state), black from ~17 s (our restart pre-empts Home's
first paint), modded home fully formed at 33–36 s. Previously ~55–60 s with a
stock-Home phase in between. Whether Home paints before the restart lands is
a race that varies by a second or two per boot.

## Standby: the proven mechanism

After power-off the set enters active standby (RAM alive) within ~3.4 s. A
power-on from there is instant with the mod still on screen. What made it go
cold was `faultmanager`: at power-off it scans
`/tmp/var/log/reports/librdx`, and any report there makes it answer
`responseSuspendRequest` with `ack:false, reason:"rebootToSuspend",
rebootReason:"rebootByFault"`; tvpowerd then reboots ~6 s after entering
standby. Captured on the bus with
`ls-monitor -f com.webos.service.tvpower` written to `/var` (not `/tmp`,
which does not survive the reboot).

Two reports were arming it.

1. The compositor restart makes `com.webos.app.inputcommon` segfault on
   teardown (`QFontDatabase::removeAllApplicationFonts`), landing ~3 s after
   the restart. The sweep meant to remove it never worked: it read names back
   from `ls`, which word-splits on the spaces every name contains and prints
   the 0x02 bytes rdxd uses in place of `/` as `?`; `rm -f` on those names
   was a no-op counted as success. The sweep now uses pathname expansion
   (raw bytes) and runs again once Home is back on the panel.
2. `webos-sddp` (Control4 discovery) segfaults in `SDDPSetDevice` (NULL
   dereference, backtrace `main → start_sddp → SDDPStart → SDDPSetDevice`)
   whenever it reads the interface list and finds a point-to-point interface
   carrying the multicast flag: the Tailscale `tun` (`/32`, no broadcast) on
   the reference set. Proven both ways: with `tailscaled` stopped it starts
   and stays active; with the tunnel present it dies within 3 s of
   `systemctl start`. A stock set has no such interface. At boot it starts at
   ~42 s, before Tailscale's hook (which sleeps 30 s) creates the tunnel, so
   it survives until the first wake re-reads interfaces - which is why it
   first looked like a wake crash. Not this mod's and not LG's for normal
   customers. Its script is gated on the set's own `enableSDDP` setting, so
   the **Instant on** toggle (`standby warm`) turns that off and Quick
   Start+ on, remembering the previous value; `standby cold` restores it and
   turns Quick Start+ off. Removing Tailscale from the set would make the
   SDDP part unnecessary.

   Nothing else on the set is affected by the tunnel: `avahi-daemon`
   (AirPlay/HomeKit), `chromecast-provisioning`, `miracast`, `appcasting`,
   `connman` all active; no faultmanager detections; no crashd or rdxd
   history; the three failed units (`broadcast-configd`, `f2io-on`, `gibbs`)
   are tuner one-shots that fail at 12-18 s, before the tunnel exists.

   Tailscale was removed from the set on 2026-09-14 (node logged out, daemon,
   init.d hook and `/media/developer/tailscale` deleted). Remote terminal
   access goes through the Unraid node's subnet routes instead; nothing on
   the set depends on a tunnel any more, and `enableSDDP` is off only because
   the Instant on toggle sets it.

Measured after both: three power-off / wake cycles of 150 s each with no
reboot, uptime carrying across, the same compositor still running, and Home
from a warm wake painting in 8 s (`evidence/home-after-warm-wake.png`).

Related facts from `tvpowerd`: `com.webos.service.tvpower.instantBootRefreshPeriod`
is 24 (hours) via configd, after which a warm set is refreshed cold once
("Wait for 1 Minute at active standby" then "Go to Cold"). There is a
`warmOwner` / `registerActiveStandbyRequest` protocol
(`{"clientName","timestamp","ack"}` responses) and a learned power-off
history at `/mnt/lg/cmn_data/tvpower/webos_offhistory`; neither needed
touching.

## The Home stub: the proven mechanism

LG's Home (`com.webos.app.home`, a Flutter app) is retired behind a web stub:
`payload/homestub` (same id, `type: web`, `appCategory: ["home"]`,
`visible: false`, a blank page) staged at `/var/lib/lumatv/homestub` and
bind-mounted over `/usr/palm/applications/com.webos.app.home`, so LumaHome is
the only Home. `lumatv homestub on|off|confirm|status`; results and the way
back in `docs/research/homestub-result.md`.

- **Order.** The Home assets bind goes in first and stays under the stub (the
  mount over the parent hides it; unmounting shows it again). Then SAM:
  `blockSystemApp` followed at once by `releaseBlockSystemApp` makes it read
  the directory again in under 0.1 s, with no SAM restart, and
  `blockedSystemAppList/USA.json` is byte-identical afterwards (md5 `26e1a4ce...`
  after dozens of cycles). `getAppInfo` then reports `type: web`. The release is
  retried: an app left blocked cannot launch. Only then is LG's instance
  stopped (`pkill` on `flutter-client -i com.webos.app.home`); with Home in
  front, SAM's `last_input_handler` opens the stub about a second later. Going
  back: unmount, block and release (`type: flutter`), then WebAppMgr's `killApp`
  on the stub page (`closeByAppId` only backgrounds it); SAM opens LG's Home
  about 3 s later.
- **The manifest must not set `handlesRelaunch`.** WAM then logs "handlesRelanch
  : true; Do not call raise()" and the stub stays behind the app the Home key
  was pressed in. Home launches skip memchute's memory check ("launch without
  memory check").
- **`/usr` is a shared mount**, so the bind and the unmount propagate into every
  app jail's mirror of the directory.
- **WebAppMgr is the stub's clock.** A compositor restart kills WAM, systemd
  restarts it, and the stub can only launch once it is back: 3 s on two boots
  and on every restart on an idle set, 56 s (stub at 65 s) on the first boot
  after an install. The fullscreen view is hidden and the container 0x0 while no
  surface exists, so nothing of LumaHome can cover that gap: black until Home
  is up. LumaHome is therefore built when the compositor starts (the container
  loads it for the base container at once), which also gives the guard its beat
  and a load error immediately.
- **WebAppMgr dies with the compositor.** After `systemctl restart
  surface-manager-daemon` (boot: restart at 35-36 s) the old WAM closes about
  2.5-3 s later and systemd starts a new one 0.1-0.3 s after that
  (`webapp-mgr.service`, `Restart=on-failure`; serving at 39 s). A web Home
  launched in between goes with the old one. SAM's own `last_input_handler`
  launches Home at about +3.4 s, into that gap, and loses it too; the tool's
  launch (`relaunch_home`) therefore waits until `webapp-mgr.service`'s
  `ExecMainStartTimestampMonotonic` differs from the value taken before the
  restart and `com.palm.webappmanager/listRunningApps` answers. Before that
  gate a boot left the panel black (the boot-5 failure in the result file),
  because the old rule took "Home running, boot path" for a boot into
  standby; it now needs a power state other than Active.
- **Qt 5.12's `Binding` does not restore a property** when its `when` ends over
  a surface that stays. The container sets the Home surface's opacity to 0 or 1
  explicitly; before that, LG's Home returning under a LumaHome that stepped
  aside stayed at opacity 0, a black screen.
- **Boot.** `autostart.sh --worker` runs `homestub-boot` first: stub in place at
  uptime 15 s in three boots, before the compositor restart (36 s), so Flutter
  Home never ran. It skips the stub when the previous boot never reached
  `boot-ok`, and a boot-time fault or two in a row turns the switch off.
  bootd's own first app is launched at 13.9 s: on a `reboot` that is the last
  input (reason `micomPower` is not a full-home boot), but a power-on that
  opens Home would start Flutter Home about 1 s before the 15 s mount and be
  killed 1.5 s later. `homeAutoLaunch` was left as the owner set it: holding
  it off would make every wake land on the last input.
- **The guard** (`lumatv homestub-watch`, one detached shell, 0.05 % of a
  core: builtin reads, a fifo for the one-second wait, one `grep` every 10 s)
  watches `/tmp/lumatv-beat`, which LumaHome rewrites once a second for as long
  as it lives. A beat unchanged for 5 s (and the file 3 s old) is a fault; the
  guard also acts at once when the compositor restarts without the module (its
  environment lacks the shadow path) and when the container writes `error` in
  place of a beat because LumaHome failed to load. A fault drops the stub
  (mode `lg`), opens Home if the stub was in front, and counts a strike; two in
  a row, or an unfinished boot, switch the stub off. Strikes clear after a
  minute of beats.
- **LumaHome and the tool talk through `/tmp`:** `lumatv-beat` (LumaHome writes),
  `lumatv-homemode` (tool writes: `stub|lg|legacy <token> [trial=<s>]`;
  `lg` steps the layer aside, the token changes with every write), `lumatv-escape`
  (the Home key writes) and `lumatv-confirm` (OK on the trial toast writes).
  The compositor may not run commands, so every action goes through a file the
  guard reads. LumaHome and the key bridge use LG's `TextFile` for all of them,
  synchronously; `XMLHttpRequest` PUTs for the beat were seen to land 5 s late.
- **Home held 650 ms** is watched by the key filter's first handler (the press
  still reaches LG's chain untouched, so a short press behaves as before). At
  650 ms it writes the request, cancels LG's own 2.5 s hold (Screen Zoom) with
  `longPressTimer.setBlockCancel(false); cancel()`, and swallows the repeats
  and the release. With no stub the layer hides itself, since LG's Home is
  already underneath.
- **Trial.** `on` writes `/tmp/.lumatv-homestub-trial` (a deadline in uptime
  seconds); the guard drops the stub when it passes. Only `confirm`, or OK on
  LumaHome's toast, writes `"homestub":true` to `config.json`; a reboot in the
  middle of a trial ends it, since the file is in tmpfs.
- **Do not run `apply` over an SSH command that can time out**: the shell dying
  mid-restart leaves the compositor on whatever it had loaded (a stale module
  that `apply` then calls current). Detach it (`nohup`) and read its output.
- **Boot direct (built 2026-11-03 behind a flag, not run on the TV).** The stub again, under the Rust shell: SAM's Home is the stub from the
  boot worker's first act while LumaTV's compositor is live, so Flutter Home never starts. Home held 10 s is the one way to LG's Home (the
  supervisor's escape: it ends everything LumaTV started, drops the stub, launches LG's Home, leaves the flag on); a reboot or the LumaTV app in
  LG's launcher brings LumaTV back. `docs/research/boot-direct.md`.

## Tried and dead

- **A LumaHome boot cover for the stub's late launch.** Built and logged on the
  set: the cover state flipped on, and the screen stayed black. The base
  container is 0x0 and invisible, and its parent view invisible too, while no
  surface exists, so a layer inside it cannot draw. Removed. Covering that gap
  needs the layer above the view (track C's compositor).
- **Holding `homeAutoLaunch` off while the stub is in place.** Nothing brought
  Flutter Home back in any test, so there was nothing for it to fix, and it
  changes where every wake lands (bootd opens the last input instead of Home).
- **Baking the mod into the hibernation image.** LG's own remake path is
  `snapshot-boot-manager --remove` then `reboot`; the next boot comes up
  `mode=making` and the kernel writes a fresh image to p54 (250 MB
  partition). Safe — worst case one cold boot, as after a firmware update —
  and exercised several times. It cannot carry the mod: the image is captured
  at ~15 s, before the 13 s floor plus a restart can finish, so the resumed
  compositor is always stock and the asset bind is absent. `snap_list` has no
  Home/sam entry, and `-m` from a live desktop would not fit against ~1.2 GB
  in use.
- **Staging the env file on p58's root** so the early `/var` would see it:
  not read (see above).
- **A unit drop-in or a `/run/systemd/system` unit**: `/etc` and `/usr` are
  read-only overlays; `/run` is writable but volatile and nothing early can
  populate it.
- **Making the restart cheaper**: the 12–16 s from restart to pixels is the
  compositor's cold start plus Home's cold start (`surface-manager.sh` kills
  every client on restart), not padding.
- **Shadowing `controllers/StarfishKeyFilter.qml`** to hook `preProcess`:
  never loaded. A marker in the shadow copy stayed silent across restarts and
  the log's own "Created a StarfishKeyFilterLoader object for /usr/lib/qt5/
  qml/KeyFilters/..." line shows the stock file running every time. Types
  reached through the module's qmldir resolve to `/usr/lib/qt5/qml` whatever
  `QML2_IMPORT_PATH` says; only relative-file references from an already-
  shadowed view (`Qt.createComponent("fullscreen/...")`, a Loader's relative
  `source`) follow the shadow. The configd key-filter list is the hook.
- **Stealing QtQuick activeFocus for the Home layer**: keys never arrive;
  the KeyFilter delivers them to the Wayland window, not through the item
  tree.
- **A multi-row app grid from `home.xml`**: appList is a fixed single row and
  a duplicated item is the same list.
- **Rewriting each app's appinfo/icon for tile plates** (the `tileicons.js`
  hack): worked, but touched app files and needed `sam` restarts; replaced by
  in-memory plate derivation in `Dock.qml`.
- **A 4K UI plane**: KMS accepts 3840x2160 but the OSD stream stays 1080p
  (torn lines), +290 MB RAM, capture breaks; the UHD OSD mode is chosen from
  boot `hwopt`, unreachable without a partition write. The OSD scaler index
  (`/sys/module/lg1k/parameters/gfx_o22_scaler_index`) changes nothing
  visible (0 breaks output).

## The other mod on this set

Starfish (`nphil/starfish`, formerly `lg-webos-mqtt`; still installed on the
set under `/var/lib/tvweb`) bind-mounts its own adblock `/etc/hosts`. That
bind stacks on top of Homebrew Channel's, which is how Homebrew's OS-update
block (four LG hosts pointed at loopback) was silently defeated: the TV found
a 1.7 GB firmware update and put its NSU alert up at boot+34 s for 30 s on
every boot. Starfish 0.34.3 carries those hosts whenever
`/var/luna/preferences/webosbrew_block_updates` exists.

tvweb used to offer QML screen saver replacements. They are gone as of tvweb
0.35.0, and the reason is worth keeping because it applies to any webOS 10
set.

The community mechanism (`webosbrew/custom-screensaver` and forks such as
`aabytt/custom-screensaver-aerial`) is a **single-file** bind:

    mount --bind our.qml /usr/palm/applications/com.webos.app.screensaver/qml/main.qml

Nothing else is touched, so the app SAM scanned is unchanged: no type change,
no SAM restart, and a boot hook re-applying it is enough. It works because on
webOS 5 to 23 the stock screen saver is a QML app - exactly the compatibility
range those projects advertise.

webOS 10 rewrote it in Flutter. The app directory holds `appinfo.json` with
`"type": "flutter"`, `data/flutter_assets/` and `lib/libapp.so`, and there is
no `qml/` directory at all, so aerial's own `apply.sh` exits "Target file does
not exist" here. tvweb's screen savers descended from that lineage, which is
why they never ran: every launch failed "Unable to start engine without AOT
data" and exited 85 ms later, and after a few of those tvpower refused all
further requests (`InvalidStatechangeRequest`) until a power cycle - the set
showed no screen saver at all. That, not the compositor widgets, was the cause
of "the screen saver never kicks in".

Rejected alternatives, all tested on the set:

- Binding our own directory over the whole app with a QML `appinfo.json` does
  run, but only after SAM re-reads the app type, which it caches at its boot
  scan (5s) while any writable filesystem arrives at ~13s. `systemctl restart
  sam` forces it and works, at the cost of a dropped Home and an `eim` crash
  whose report makes faultmanager reboot the set at the next power-off. It
  would also need repeating every boot.
- A copy under `/media/developer/apps` or `/media/cryptofs/apps` with the same
  app id is ignored: SAM dedupes by id and the system copy wins. Confirmed on
  two cold boots.

With stock restored, LG's idle detector `com.webos.service.nop` calls
`power2/turnOnScreenSaver` exactly 180 s after the last input and the stock app
stays up. Idle time is 3 minutes; `screenSaverTime` is not a settingsservice
key on this firmware. A Flutter build of our own would be the only native route
and was not attempted.

LumaTV's own saver does not replace that app. While Home is in front it is on
tvpower's screen saver list and answers the idle question with no, so the app
is never started (`docs/research/saver-own-result.md`; on the set the list, the
no on both lists, the idle timer's question about 176 s after the last key and
every 180 s after that, the key that ends it and a power-key standby (the list
keeps the client and the question after the wake is answered no) work; the
Magic Remote's pointer and the video saver are not yet tried).

## Compositor restart side effects still worth knowing

A bare `systemctl restart surface-manager-daemon` on stock firmware, no mod,
makes stock apps segfault on teardown. `faultmanager`'s policy is in
`/etc/faultmanager/faultconf.json`; `getFaultStatus` lists what it has seen.
The mod removes only the reports its own restart produced.

## Before a package or a hand deploy

`python3 tests/qmlhost/compile_all.py` compiles every QML file of the surface with the set's import layout and exits 1 on any syntax,
type, property or import error (a file that does not compile is a layer that never builds: Settings once left the panel on a bare
wallpaper). `tools/build-ipk.sh` runs it and stops on a failure or a missing PyQt5. A hand deploy (sftp of `payload/compositor/lumatv`
into the shadow module) runs it first, then loads each changed surface in the offline host (`tests/qmlhost/qmlhost.py <file>`), which
compiles and runs it and prints any warning; `LS` must come from `import WebOSCompositorBase 1.0` (`tests/test_ls_import.py`).

## Measuring again

- Cold boot on demand: `snapshot-boot-manager --remove; reboot` (expect the
  "making" splash once). Normal reboot: `reboot`.
- Whether the first compositor is stock: its `/proc/<pid>/environ`
  `QML2_IMPORT_PATH`, and `awk '{print int($22/100)}' /proc/<pid>/stat` for
  its start second.
- Panel timeline during boot: a background loop calling `executeOneShot`
  every 2 s from the early shim, recording `writtenBytes`; frames in
  `evidence/boot/` came from that.
- Standby: `ls-monitor -f com.webos.service.tvpower > /var/lib/lumaglass/x.log`
  before `luna://com.webos.service.tvpower/power2/powerOff
  '{"reason":"remoteKey"}'`; wake with a WoL packet; compare `/proc/uptime`
  before and after. SSH survives active standby.

## Research

`research/home-launcher-replacements.md` surveys other rooted-webOS home
replacements and the input-hook tooling around them; it informed the choice
to mod the compositor and Home in place rather than launch over them.

Prior art worth reading before designing anything new:

- `webosbrew/custom-screensaver` and its fork
  `aabytt/custom-screensaver-aerial` — the single-file bind over
  `qml/main.qml`, and the cleanest example of modding a stock app without
  touching what SAM scanned. Its compatibility stopping at webOS 23 is the
  tell that LG changed the app's runtime.
- `webosbrew/webos-homebrew-channel` — the root elevation, the `init.d`
  runner this mod hooks, the failsafe flag, and the `/etc/hosts` update
  block.
- `openlgtv` — firmware archaeology rather than runtime modding:
  `epk2extract` unpacks LG firmware images (useful for reading a stock app or
  binary from a newer release without owning that set), plus buildroot trees
  and `nsu_emu`, an update-server emulator. Nothing needed for this project,
  but it is where to look when a question is "what changed in firmware X".

- 2026-11-24 08:51: compositor installed (applied now, video check passed) from main 336d3233: lumatv-compositor 3ba09192 -> d852d121, lib/x1heapshim.so 3ecc4c5b -> af201702, lumatv-ui 686031e6 -> fdefd797 (animated rounded clip a3410656; b3b876b8 reverted). LumaGame build-id f1248b3fd5686f98 (lumagame-ui 2f1fd7ad, same main) installed 08:07. Rounded corners during the morph not yet checked on screen.
