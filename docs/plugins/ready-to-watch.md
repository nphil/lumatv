# Ready to watch

Tells the TV when a title requested in Marquee (through Seerr) has finished downloading into Plex. Off until enabled in Settings, Plugins, Ready to watch.

The LumaTV server (`lumatv-server`, `/api/ready`) listens to Plex's notification websocket and to Seerr, and keeps a short queue of finished requests. The helper (`helper/app/src/ready.rs`) fetches it while the plugin is on and the screen is on, and publishes the `ready` topic: `{chip, items}`, at most 6 items and nothing older than 10 minutes, with the poster and backdrop saved under the helper's data directory. The screen's card (`rustui/ui/src/system/ready.rs`) reads that topic.

Everyone's requests show, with the requester named. Only requested titles are announced, and nothing sounds.

## Gate

An item passes `dnd::admit_ready`: it is held only when every requester is snoozed, or Do Not Disturb or a snooze of the whole `plugin:ready` kind is on. A held item is never published; it is recorded as missed with an "Open in Marquee" button. Held OK on a card opens the snooze sheet (this requester, or all Ready to watch alerts).

## Card

Single title, a show's new episodes grouped on one card, or several titles stacked. It stands 10 s in the notification column (below the status bar, right side), Back dismisses it, OK opens the title in Marquee (`com.beb.plxnative`, launch parameter `open`). Titles that finish within 4 s of each other share one card; a stack shows four titles and counts the rest. At 200 % text the card drops the poster and genres to stay above the bottom quarter. It moves only as it slides in and out: no drift. Over playing full-screen video it is a small dim chip for 6 s with no keys, or, with that setting off, it waits until the video ends.

## Settings

Switch, connection, what is snoozed, server address, the chip over video, and "Send a test".
