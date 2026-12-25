"""The XL build's boot logo part (UPD-23, UPD-37): the same spectrum bars as the standard build's.

    python3 tools/xllogo.py render              (needs Pillow with FreeType; writes the committed body)
    python3 tools/xllogo.py part BUILD OUT      (no packages: the part file for a build, as mkbtf.sh xl calls it)

The body is the standard part's format (ferrite-ui logo.rs): ring length u16, windings length u16, the ring's
bytes, the windings' bytes, each mask 112 px run-length encoded as tools/mkassets.py writes the standard one. Its masks come from tools/art.py. The body is committed (tools/xllogo/logo-xl.body) because the release job's Python has no Pillow, like the
APRS symbols.
"""
import os
import struct
import sys
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))
BODY = os.path.join(HERE, "xllogo", "logo-xl.body")
SIZE = 112
MAGIC, FORMAT, HEADER = b"FLGO", 1, 32
SLOT = 0x8000  # ferrite_core::part::LOGO: 32 KB at 0x240000


def render():
    """The body from tools/art.py's shapes."""
    sys.path.insert(0, HERE)
    import art
    from mkassets import rle
    ring = rle(art.mask(SIZE, art.base), SIZE, SIZE)
    wind = rle(art.mask(SIZE, art.bars), SIZE, SIZE)
    return struct.pack("<HH", len(ring), len(wind)) + ring + wind


def part(build, body):
    """The part file: ferrite_core::part's 32-byte header for `build` (at most 16 bytes), then the body."""
    b = build.encode()
    assert len(b) <= 16, "a build ID is 16 bytes at most"
    h = MAGIC + struct.pack("<HH", FORMAT, 0) + b.ljust(16, b"\0") + struct.pack("<II", len(body), zlib.crc32(body))
    out = h + body
    assert len(out) <= SLOT, f"logo.bin: {len(out)} bytes, the slot holds {SLOT}"
    return out


def main(argv):
    if argv[:1] == ["render"]:
        body = render()
        os.makedirs(os.path.dirname(BODY), exist_ok=True)
        open(BODY, "wb").write(body)
        print(f"{os.path.relpath(BODY)}: {len(body)} bytes")
    elif argv[:1] == ["part"] and len(argv) == 3:
        open(argv[2], "wb").write(part(argv[1], open(BODY, "rb").read()))
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main(sys.argv[1:])
