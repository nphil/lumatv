#!/usr/bin/env python3
"""Renders the clock page (alarms, timers, stopwatch), the alarm editor, the ring sheet and the running-timer pill on the host harness
(`lumatv-ui --host`), dark and light, at 100 % and 200 % text, and builds one contact sheet beside the mock-up.

    python3 tests/render_rust_clock.py [--out DIR] [--sheet FILE] [--mock FILE] [--only a,b]
"""
import argparse
import json
import os
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import rust_home_host as H  # noqa: E402

NOW = int(time.time() * 1000)
LAYOUT = {"grid": {"rows": 4}, "widgets": [{"id": "clock", "type": "clock", "col": 0, "row": 0, "span": 3, "rows": 2, "title": "Clock"}]}
ALARMS = [
    {"id": "a1", "label": "Wake up", "hour": 6, "minute": 45, "days": 31, "sound": 1, "snooze": 10, "on": True},
    {"id": "a2", "label": "Weekend lie-in", "hour": 9, "minute": 30, "days": 96, "sound": 0, "snooze": 5, "on": False},
    {"id": "a3", "label": "", "hour": 22, "minute": 15, "days": 0, "sound": 3, "snooze": 0, "on": True},
]
TIMERS = [{"id": "t1", "label": "Pasta", "total": 600000, "end": NOW + 400000}, {"id": "t2", "label": "", "total": 300000, "left": 120000}]
DATA = {"alarms": ALARMS, "timers": TIMERS, "next": {"id": "a1", "at": NOW + 8 * 3600_000}}
RING = dict(DATA, ring={"kind": "alarm", "id": "a1", "label": "Wake up", "h": 6, "m": 45, "phase": "ringing", "since": NOW, "snoozeMs": 600000})
TIMER_RING = dict(DATA, ring={"kind": "timer", "id": "t1", "label": "Pasta", "h": 0, "m": 0, "phase": "ringing", "since": NOW, "snoozeMs": 60000})
APP = {"app": "com.example.app", "home": False, "covered": False}
PILL = {"alarms": ALARMS, "timers": [{"id": "t1", "label": "Pasta", "total": 600000, "end": NOW + 600000 + 4000}]}

# name: (clock topic, keys after the page opens, whether an app is in front)
SCENES = {
    'alarms': (DATA, ['down', 'ok'], False),
    'timers': (DATA, ['down', 'ok', 'up', 'right'], False),
    'stopwatch': (DATA, ['down', 'ok', 'up', 'right', 'right', 'down', 'ok'], False),
    'editor': (DATA, ['down', 'ok', 'ok'], False),
    'ring': (RING, [], True),
    'ring-timer': (TIMER_RING, [], True),
    'pill': (PILL, [], True),
}


def rebased(v, by):
    """The scene's times moved to now: the scenes run minutes apart and a timer's pill depends on when it started."""
    if isinstance(v, dict):
        return {k: (x + by if k in ('end', 'since', 'at') else rebased(x, by)) for k, x in v.items()}
    if isinstance(v, list):
        return [rebased(x, by) for x in v]
    return v


def render(name, mode, scale, out):
    data, keys, app = SCENES[name]
    data = rebased(data, int(time.time() * 1000) - NOW)
    steps = [H.RustHome.k(1500, *keys)] if keys else []
    snap_at = 1500 + 200 * len(keys) + 900
    path = os.path.join(out, '%s-%s-%s.png' % (name, mode, int(scale * 100)))
    steps.append(['--snap', '%d:%s' % (snap_at, path)])
    extra = ['--helper', '100:clock:' + json.dumps(data)]
    if app:
        extra += ['--push', '60:foreground:' + json.dumps(APP)]
    H.RustHome().host(snap_at + 600, steps=steps, layout=LAYOUT, mode=mode, scale=scale if scale != 1 else None, kinds='home,clock', extra=extra)
    return path


def sheet(paths, mock, dest):
    from PIL import Image, ImageDraw
    cell_w = 600
    tiles = []
    for label, p in paths:
        im = Image.open(p).convert('RGB')
        im = im.resize((cell_w, cell_w * im.height // im.width))
        tiles.append((label, im))
    cols = 4
    rows = -(-len(tiles) // cols)
    ch = tiles[0][1].height + 26
    mk = Image.open(mock).convert('RGB')
    mk = mk.resize((cols * cell_w, mk.height * cols * cell_w // mk.width))
    img = Image.new('RGB', (cols * cell_w, rows * ch + mk.height + 30), (24, 24, 24))
    d = ImageDraw.Draw(img)
    for i, (label, im) in enumerate(tiles):
        x, y = (i % cols) * cell_w, (i // cols) * ch
        d.text((x + 6, y + 6), label, fill=(230, 230, 230))
        img.paste(im, (x, y + 26))
    d.text((6, rows * ch + 6), 'mock-up', fill=(230, 230, 230))
    img.paste(mk, (0, rows * ch + 30))
    img.save(dest)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--out', default=os.path.join(os.environ.get('R2S', '/tmp'), 'shots', 'alarms'))
    ap.add_argument('--sheet')
    ap.add_argument('--mock', default='/data/home/lgtv/round2/mock/clock/sheet-alarms-timers.png')
    ap.add_argument('--only')
    a = ap.parse_args()
    os.makedirs(a.out, exist_ok=True)
    names = a.only.split(',') if a.only else list(SCENES)
    done = []
    for name in names:
        for mode, scale in (('dark', 1.0), ('light', 1.0), ('dark', 2.0)):
            done.append(('%s %s %d%%' % (name, mode, scale * 100), render(name, mode, scale, a.out)))
    if a.sheet:
        sheet(done, a.mock, a.sheet)


if __name__ == '__main__':
    main()
