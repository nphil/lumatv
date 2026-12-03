#!/usr/bin/env python3
"""Renders the Smart home card on the host harness (`lumatv-ui --host`, Home in front), dark and light, at 100 % and 200 % text, from the
fixture tests/fixtures/onhome-r2.json: the card at several sizes, the room row, the scroll fades, one of each kind at each size, and a profile
with pins and hidden things. The pictures go to --out (never into the repository); `--sheet` lays them on one contact sheet.

    python3 tests/render_rust_smarthome.py --out DIR [--only a,b] [--sheet sheet.png] [--list]
"""
import argparse
import copy
import http.server
import json
import math
import os
import struct
import sys
import threading
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import rust_home_host as home  # noqa: E402

FIXTURE = os.path.join(HERE, 'fixtures', 'onhome-r2.json')
PORT = 18951
FRAME = (1920, 1080)
KEYS_AT = 1800
SNAP_AT = 4200


def fixture():
    with open(FIXTURE) as f:
        return json.load(f)


def layout(span=6, rows=9, row=0):
    # centred under the status bar, so that Down from the bar reaches it
    col = (12 - span) // 2
    return {"grid": {"rows": 16}, "widgets": [
        {"id": "smart", "type": "onhome", "col": col, "row": row, "span": span, "rows": rows, "title": "Smart home"},
        {"id": "dock", "type": "dock", "col": 0, "row": 12, "span": 12, "rows": 4, "tile": 100, "gap": 16, "padY": 30, "fade": 90}]}


def many_rooms(doc, n=9, names=None):
    """The fixture's things spread over `n` rooms, so that the row has more than it can hold."""
    doc = copy.deepcopy(doc)
    names = names or ['Kitchen', 'Living room', 'Bedroom', 'Garage', 'Office', 'Bathroom', 'Garden', 'Hall', 'Basement', 'Attic'][:n]
    for i, t in enumerate(doc['tiles']):
        t['area'] = names[i % len(names)]
    return doc, names


def history_points():
    now = int(time.time() * 1000)
    span = 86400000
    pts = [[now - span + i * span // 120, round(20.5 + 2.2 * math.sin(i / 20.0) + 0.25 * math.sin(i * 1.7), 2)] for i in range(121)]
    lo, hi = min(pts, key=lambda p: p[1]), max(pts, key=lambda p: p[1])
    return now, span, pts, lo, hi


def bmp(w, h):
    stride = (w * 3 + 3) // 4 * 4
    rows = b''.join(bytes(((x * 255 // max(w, 1)) if k == 0 else (y * 255 // max(h, 1)) if k == 1 else 140) for x in range(w) for k in range(3))[:stride].ljust(stride, b'\0') for y in range(h))
    return b'BM' + struct.pack('<IHHI', 54 + len(rows), 0, 0, 54) + struct.pack('<IiiHHIIiiII', 40, w, h, 1, 24, 0, len(rows), 2835, 2835, 0, 0) + rows


class Quiet(http.server.ThreadingHTTPServer):
    def handle_error(self, request, client_address):
        pass


class Helper(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def send(self, ctype, body):
        self.send_response(200)
        self.send_header('Content-Type', ctype)
        self.send_header('Content-Length', str(len(body)))
        self.send_header('Connection', 'close')
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        if self.path.startswith('/v1/state'):
            return self.send('application/json', json.dumps({"ok": True, "boot": 1, "seq": 0, "topics": {}}).encode())
        if self.path.startswith('/v1/events'):
            time.sleep(1.0)
            return self.send('application/json', json.dumps({"ok": True, "boot": 1, "seq": 0, "events": []}).encode())
        query = dict(p.split('=', 1) for p in self.path.partition('?')[2].split('&') if '=' in p)
        if '/frame' in self.path:
            return self.send('image/bmp', bmp(int(query.get('w', 320)), int(query.get('h', 180))))
        now, span, pts, lo, hi = history_points()
        doc = {"id": query.get('id', ''), "range": query.get('range', '24h'), "from": now - span, "to": now, "source": "history", "kind": "number", "unit": "\u00b0F", "class": "temperature", "points": pts,
               "stats": {"min": lo[1], "max": hi[1], "avg": 20.5, "min_at": lo[0], "max_at": hi[0], "now": 21.4, "now_at": now}}
        self.send('application/json', json.dumps({"history": doc}).encode())

    def do_POST(self):
        self.rfile.read(int(self.headers.get('Content-Length') or 0))
        self.send('application/json', b'{"ok": true}')


def arrangement(base, **over):
    a = copy.deepcopy(base)
    a.update(over)
    return a


def sized(doc, size):
    return {"sizes": {t['id']: size for t in doc['tiles']}}


def scenes():
    fx = fixture()
    onhome, arr, cams = fx['onhome'], fx['onhome_arrange'], fx['cameras']
    crowd, rooms = many_rooms(onhome)
    real, _ = many_rooms(onhome, names=['Backyard', 'Dining Room', 'Exterior', 'Front Yard', 'Garage', 'Hall'])
    out = {}

    def scene(name, mode='dark', scale=None, doc=None, arrange=None, lay=None, keys=(), crop=None):
        out[name] = dict(mode=mode, scale=scale, doc=doc or onhome, arrange=arrange or arr, lay=lay or layout(), keys=list(keys), crop=crop)

    all_view = arrangement(arr, view='All')
    scene('all-6x9', arrange=all_view)
    scene('room-kitchen', arrange=arr)
    scene('all-6x9-light', mode='light', arrange=all_view)
    scene('all-6x9-200', scale=2.0, arrange=all_view)
    scene('card-4x4', arrange=all_view, lay=layout(span=4, rows=4))
    scene('card-3x3', arrange=all_view, lay=layout(span=3, rows=3))
    scene('scrolled', arrange=all_view, lay=layout(span=4, rows=4), keys=['down'] * 4)
    scene('small', arrange=arrangement(all_view, sizes={t['id']: 'small' for t in onhome['tiles']}))
    scene('wide', arrange=arrangement(all_view, sizes={t['id']: 'wide' for t in onhome['tiles']}))
    scene('large', arrange=arrangement(all_view, sizes={t['id']: 'large' for t in onhome['tiles']}), lay=layout(span=8, rows=9))
    scene('rooms-first', doc=crowd, arrange=arrangement(all_view), lay=layout(span=4, rows=5))
    scene('rooms-last', doc=crowd, arrange=arrangement(all_view, view=rooms[-1]), lay=layout(span=4, rows=5))
    scene('rooms-real', doc=real, arrange=arrangement(all_view), lay=layout(span=6, rows=6))
    scene('rooms-real-focus', doc=real, arrange=arrangement(all_view), lay=layout(span=6, rows=6), keys=['down'])
    scene('pins-hidden', arrange=arrangement(arr, view='All'))
    for name in list(out):
        out[name]['cams'] = dict(cams, state='ready')
    return out


def render(name, sc, outdir):
    topic = {"onhome": sc['doc'], "onhome_arrange": sc['arrange'], "cameras": sc['cams']}
    steps = []
    # into the card: the first card has the keys when Home's first row is reached
    keys = ['down', 'ok'] + sc['keys']
    for i, k in enumerate(keys):
        at = KEYS_AT + 250 * i
        steps += [['--key', '%d:%s' % (at, k), '--key', '%d:%s:up' % (at + 40, k)]]
    path = os.path.join(outdir, name + '.png')
    steps += [['--snap', '%d:%s' % (SNAP_AT + 250 * len(keys), path)]]
    server = Quiet(('127.0.0.1', PORT), Helper)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    try:
        h = home.RustHome()
        h.host(SNAP_AT + 250 * len(keys) + 1500, steps=steps, layout=sc['lay'], feeds=topic, mode=sc['mode'], scale=sc['scale'], extra=['--port', str(PORT), '--helper-port', str(PORT)])
    finally:
        server.shutdown()
        server.server_close()
    return path


def sheet(paths, dest, mocks=()):
    from PIL import Image, ImageDraw
    thumbs = []
    for p in list(paths) + list(mocks):
        im = Image.open(p).convert('RGB')
        im.thumbnail((780, 600))
        thumbs.append((os.path.basename(p), im))
    cols = 3
    rows = (len(thumbs) + cols - 1) // cols
    cw, ch = 800, 640
    s = Image.new('RGB', (cols * cw, rows * ch), (24, 24, 28))
    d = ImageDraw.Draw(s)
    for i, (label, im) in enumerate(thumbs):
        x, y = (i % cols) * cw + 10, (i // cols) * ch + 30
        d.text((x, y - 22), label, fill=(230, 230, 230))
        s.paste(im, (x, y))
    s.save(dest)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--out', required=True)
    ap.add_argument('--only', default='')
    ap.add_argument('--list', action='store_true')
    ap.add_argument('--sheet', default='')
    ap.add_argument('--mocks', default='')
    a = ap.parse_args()
    all_scenes = scenes()
    if a.list:
        print('\n'.join(all_scenes))
        return
    os.makedirs(a.out, exist_ok=True)
    names = [n for n in all_scenes if not a.only or n in a.only.split(',')]
    paths = [render(n, all_scenes[n], a.out) for n in names]
    if a.sheet:
        sheet(paths, a.sheet, [m for m in a.mocks.split(',') if m])


if __name__ == '__main__':
    main()
