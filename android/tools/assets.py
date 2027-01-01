#!/usr/bin/env python3
"""The app's two data files, made from their sources:

    python3 android/tools/assets.py countries                       # countries.txt, the firmware's own table (country.rs)
    python3 android/tools/assets.py world ne_50m_admin_0_countries.geojson     # world.dat, Natural Earth (public domain)

world.dat: for each outline the number of points (u16), then longitude and latitude (i16 each, 0.01 degree), big-endian."""
import json
import os
import re
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "..", "app", "src", "main", "assets")
TOLERANCE, SMALLEST = 0.06, 0.25  # degrees: how far an outline may move, and the least an island measures


def countries():
    src = open(os.path.join(HERE, "..", "..", "crates", "ferrite-core", "src", "country.rs"), encoding="utf-8").read()
    table = re.search(r'const PLACES: &str = "\\\n(.*?)";', src, re.S).group(1)
    return "".join(f"{s[:2]}|{s[2:]}\n" for s in table.split("\n") if s and s != "\\")


def simplify(pts, tol):
    """Douglas-Peucker, without recursion."""
    keep = [False] * len(pts)
    keep[0] = keep[-1] = True
    stack = [(0, len(pts) - 1)]
    while stack:
        a, b = stack.pop()
        (x1, y1), (x2, y2) = pts[a], pts[b]
        dx, dy = x2 - x1, y2 - y1
        n = (dx * dx + dy * dy) ** 0.5
        far, at = 0, None
        for i in range(a + 1, b):
            x, y = pts[i]
            d = abs(dx * (y - y1) - dy * (x - x1)) / n if n else ((x - x1) ** 2 + (y - y1) ** 2) ** 0.5
            if d > far:
                far, at = d, i
        if far > tol:
            keep[at] = True
            stack += [(a, at), (at, b)]
    return [p for p, k in zip(pts, keep) if k]


def world(path):
    out, rings, points = bytearray(), 0, 0
    for f in json.load(open(path, encoding="utf-8"))["features"]:
        g = f["geometry"]
        for poly in g["coordinates"] if g["type"] == "MultiPolygon" else [g["coordinates"]]:
            for ring in poly:
                xs, ys = [p[0] for p in ring], [p[1] for p in ring]
                if max(max(xs) - min(xs), max(ys) - min(ys)) < SMALLEST:
                    continue
                ring = simplify([tuple(p[:2]) for p in ring], TOLERANCE)
                if len(ring) < 4:
                    continue
                out += struct.pack(">H", len(ring))
                for x, y in ring:
                    out += struct.pack(">hh", round(x * 100), round(y * 100))
                rings, points = rings + 1, points + len(ring)
    print(f"{rings} outlines, {points} points, {len(out)} bytes")
    return bytes(out)


if __name__ == "__main__":
    if sys.argv[1:2] == ["countries"]:
        open(os.path.join(OUT, "countries.txt"), "w", encoding="utf-8", newline="\n").write(countries())
    elif sys.argv[1:2] == ["world"] and len(sys.argv) == 3:
        open(os.path.join(OUT, "world.dat"), "wb").write(world(sys.argv[2]))
    else:
        sys.exit(__doc__)
