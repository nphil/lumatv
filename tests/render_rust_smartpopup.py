#!/usr/bin/env python3
"""Renders the Smart home pop-up of every kind of card on the host harness (`lumatv-ui --host`, the shell's own logic and engine on Mesa): a lamp
(simple and with its colour wheel), a plain lamp, a fan, a switch, a scene, a cover, a lock and its question, a thermostat, a sensor's day with the
cursor moved and its week, a binary sensor, the media player, a camera and the hidden list; pinned and unpinned footers, dark and light, 100 % and
200 % text. The cards come from tests/fixtures/onhome-r2.json; the helper's history is host_budget.FakeHelper.

    python3 tests/render_rust_smartpopup.py [--out DIR] [--only a,b] [--sheet FILE] [--bin PATH]

`SCENES` are (name, item, how it is opened, keys after it, the pin state). The stills are written to --out; --sheet makes one contact sheet of
them (dark/light, 100/200 %) beside the mock stills of the brief.
"""
import argparse
import json
import time
import os
import sys
import threading
import http.server

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, '..'))
sys.path.insert(0, HERE)
import rust_home_host as H  # noqa: E402
import host_budget as B  # noqa: E402

FIXTURE = os.path.join(HERE, 'fixtures', 'onhome-r2.json')
#: the arrangement's order
ORDER = ['273', '274', '275', 'light.kitchen_color', 'switch.coffee', 'scene.movie', 'light.hall_plain', 'fan.bedroom', 'climate.hall', 'cover.blinds',
         'sensor.hall_temperature', 'binary_sensor.front_door', 'lock.front_door', 'media_player.tv']
LAYOUT = {"grid": {"rows": 16}, "widgets": [
    {"id": "smart", "type": "onhome", "col": 0, "row": 0, "span": 3, "rows": 16, "title": "Smart home"}]}

# name: (item, 'ok' or 'hold', the keys inside the pop-up, pinned)
SCENES = {
    'light': ('light.kitchen_color', 'hold', [], False),
    'light-wheel': ('light.kitchen_color', 'hold', ['down', 'right', 'right', 'right', 'right', 'right', 'right', 'right', 'right', 'ok'], True),
    'light-plain': ('light.hall_plain', 'hold', [], False),
    'fan': ('fan.bedroom', 'hold', [], False),
    'switch': ('switch.coffee', 'hold', [], False),
    'scene': ('scene.movie', 'hold', [], False),
    'cover': ('cover.blinds', 'ok', [], True),
    'lock': ('lock.front_door', 'hold', [], False),
    'lock-ask': ('lock.front_door', 'ok', [], False),
    'media': ('media_player.tv', 'ok', [], False),
    'thermostat': ('climate.hall', 'ok', [], False),
    'sensor-24h': ('sensor.hall_temperature', 'ok', ['up', 'left', 'left', 'left'], False),
    'sensor-7d': ('sensor.hall_temperature', 'ok', ['down', 'right'], False),
    'binary': ('binary_sensor.front_door', 'ok', [], False),
    'camera': ('273', 'ok', [], False),
    'hidden': ('Hidden', 'ok', [], False),
}
PINNED = ['light.kitchen_color', 'cover.blinds']


def arrange(hidden):
    a = json.load(open(FIXTURE))['onhome_arrange']
    return dict(a, order=ORDER, hidden=hidden, sizes={}, pins={'All': PINNED}, view='All')


def feeds(hidden):
    d = json.load(open(FIXTURE))
    tiles = [t for t in d['onhome']['tiles']]
    return {'onhome': dict(d['onhome'], tiles=tiles), 'onhome_arrange': arrange(hidden), 'cameras': d['cameras']}


class Helper(B.FakeHelper):
    """host_budget's helper, but a door's history is the states it was in (a bar of them), as the helper's is, and the cameras give their stills."""

    def do_GET(self):
        if self.path.startswith('/v1/onhome/history') and 'id=binary_sensor' in self.path:
            query = dict(part.split('=', 1) for part in self.path.partition('?')[2].split('&') if '=' in part)
            rng = query.get('range', '24h')
            span = {'1h': 3600, '6h': 6 * 3600, '24h': 86400, '7d': 7 * 86400, '30d': 30 * 86400}.get(rng, 86400) * 1000
            now = int(time.time() * 1000)
            cuts = [now - span + span * k // 12 for k in range(13)]
            states = ['off', 'off', 'on', 'off', 'off', 'off', 'on', 'on', 'off', 'off', 'off', 'off']
            bands = [[cuts[k], cuts[k + 1], states[k]] for k in range(12)]
            return self.reply({"history": {"id": query.get('id', ''), "range": rng, "from": now - span, "to": now, "source": "history", "kind": "binary",
                                           "class": "door", "bands": bands, "changes": 4, "now": "off", "last_change": cuts[8]}})
        return super().do_GET()


B.OWNER = True


def host(steps, wait, hidden, mode='dark', scale=None):
    server = http.server.ThreadingHTTPServer(('127.0.0.1', 0), Helper)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    port = server.server_address[1]
    try:
        return H.RustHome().host(wait, steps, layout=LAYOUT, feeds=feeds(hidden), mode=mode, scale=scale, extra=['--port', str(port), '--helper-port', str(port)])
    finally:
        server.shutdown()
        server.server_close()


ENTER = [H.RustHome.k(1200, *(['up'] * 8)), H.RustHome.k(3200, 'down', 'ok')]
START = 4800
#: the time between arrows: the card scrolls to what is in front, and an arrow in the middle of that is not taken
SPACE = 450


#: the one column the narrow card makes, in the order it lays them (the pins first, then the cameras, then the arrangement's order)
COLUMN = ['light.kitchen_color', 'cover.blinds', '273', '274', '275', 'switch.coffee', 'scene.movie', 'light.hall_plain', 'fan.bedroom', 'climate.hall',
          'sensor.hall_temperature', 'binary_sensor.front_door', 'lock.front_door', 'media_player.tv']


def render(name, mode, scale, out, binary=None):
    item, how, keys, _ = SCENES[name]
    hidden = ['switch.coffee'] if name == 'hidden' else []
    column = [i for i in COLUMN if i not in hidden] + (['Hidden'] if hidden else [])
    nav = ['down'] * column.index(item)
    t = START
    steps = list(ENTER)
    for k in nav:
        steps.append(H.RustHome.k(t, k))
        t += SPACE
    t += 300
    steps.append(['--eval', '%d:home' % t])
    if how == 'hold':
        steps.append(H.RustHome.hold(t + 200, 'ok', 900))
        t += 200 + 900 + 600
    else:
        steps.append(H.RustHome.k(t + 200, 'ok'))
        t += 200 + 600
    if name.startswith('sensor'):
        t += 1200
    if keys:
        steps.append(H.RustHome.k(t, *keys))
        t += len(keys) * 200 + 800
    steps.append(['--eval', '%d:home' % t])
    path = os.path.join(out, '%s-%s-%d.png' % (name, mode, int(scale * 100)))
    steps.append(['--snap', '%d:%s' % (t + 200, path)])
    if binary:
        H.BIN = binary
    _, evals, _ = host(steps, t + 800, hidden, mode, scale)
    print(name, mode, scale, 'in front:', evals[0]['onhome']['focus'], '-> pop-up:', evals[-1]['onhome']['sheetKind'], flush=True)
    return path


# the dock sheet: (name, the tile's place on the dock, the active profile); every app answers removable, so that what hides Uninstall is the rule
DOCK_LAYOUT = {"grid": {"rows": 16}, "widgets": [{"id": "dock", "type": "dock", "col": 0, "row": 12, "span": 12, "rows": 4, "tile": 100, "gap": 16, "padY": 30, "fade": 90}]}
DOCK_SCENES = {
    'dock-owner': (1, 'nitin'),
    'dock-profile': (1, 'isabel'),
    'dock-lg': (8, 'nitin'),
    'dock-all-apps': (0, 'nitin'),
}


def render_dock(name, mode, scale, out, binary=None):
    place, active = DOCK_SCENES[name]
    if binary:
        H.BIN = binary
    real = H.launch_points
    H.launch_points = lambda: [dict(p, removable=True) for p in real()]
    try:
        # down onto the dock, all the way left (All Apps), then to the tile
        steps = [H.RustHome.k(1500, 'down'), H.RustHome.k(2200, *(['left'] * 14 + ['right'] * place))]
        t = 2800 + 200 * (14 + place)
        steps += [H.RustHome.hold(t, 'ok', 900), ['--eval', '%d:home' % (t + 1400)]]
        path = os.path.join(out, '%s-%s-%d.png' % (name, mode, int(scale * 100)))
        steps.append(['--snap', '%d:%s' % (t + 1600, path)])
        server = http.server.ThreadingHTTPServer(('127.0.0.1', 0), Helper)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        port = server.server_address[1]
        try:
            _, evals, _ = H.RustHome().host(t + 2400, steps, layout=DOCK_LAYOUT, feeds={'profiles': H.profiles(active=active, locked=())}, mode=mode, scale=scale, extra=['--port', str(port), '--helper-port', str(port)])
        finally:
            server.shutdown()
            server.server_close()
    finally:
        H.launch_points = real
    print(name, mode, scale, 'layer:', evals[-1].get('layer'), flush=True)
    return path


def sheet(paths, dest):
    """One contact sheet: the pop-up of each scene cropped from its stills, dark and light at 100 % and 200 % (two scenes to a row), and the
    mock stills of the brief under them."""
    from PIL import Image, ImageDraw
    crop, cell, label = (320, 0, 1600, 1080), (300, 253), 14
    names = list(dict.fromkeys(os.path.basename(p).rsplit('-', 2)[0] for p in paths))
    order = ['dark-100', 'light-100', 'dark-200', 'light-200']
    per_row, mock_w = 2, 800
    rows = (len(names) + per_row - 1) // per_row
    mocks = [Image.open(os.path.join('/data/home/lgtv/round2/mock', n)).convert('RGB') for n in ('sheets.png', 'sensor-sheet.png', 'pin-move.png')]
    mocks = [m.resize((mock_w, round(m.height * mock_w / m.width))) for m in mocks]
    width = per_row * len(order) * cell[0]
    img = Image.new('RGB', (width, rows * (cell[1] + label) + max(m.height for m in mocks) + label), (24, 24, 24))
    d = ImageDraw.Draw(img)
    for n, name in enumerate(names):
        for k, look in enumerate(order):
            f = os.path.join(os.path.dirname(paths[0]), '%s-%s.png' % (name, look))
            if not os.path.exists(f):
                continue
            t = Image.open(f).convert('RGB').crop(crop)
            t.thumbnail(cell)
            x, y = ((n % per_row) * len(order) + k) * cell[0], (n // per_row) * (cell[1] + label)
            img.paste(t, (x, y + label))
            d.text((x + 3, y + 1), '%s %s' % (name, look), fill=(255, 255, 255))
    y = rows * (cell[1] + label)
    d.text((3, y + 1), 'mocks: sheets, sensor-sheet, pin-move', fill=(255, 255, 255))
    for k, m in enumerate(mocks):
        img.paste(m, (k * mock_w, y + label))
    img.save(dest)
    print(len(names), 'scenes ->', dest, img.size)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--out', default=os.path.join(os.environ.get('CODY_DATA_SCRATCH', '/tmp'), 'r2', 'shots', 'smart-popup'))
    ap.add_argument('--only', default='')
    ap.add_argument('--looks', default='dark:1,dark:2,light:1,light:2')
    ap.add_argument('--sheet', default='')
    ap.add_argument('--bin', default='')
    a = ap.parse_args()
    os.makedirs(a.out, exist_ok=True)
    names = a.only.split(',') if a.only else list(SCENES)
    paths = []
    for look in a.looks.split(','):
        mode, scale = look.split(':')
        for n in names:
            paths.append((render_dock if n in DOCK_SCENES else render)(n, mode, float(scale), a.out, a.bin or None))
    if a.sheet:
        sheet(paths, a.sheet)


if __name__ == '__main__':
    main()
