#!/usr/bin/env python3
"""The radio's FT8 and FT4 contacts to an ADIF file, for a logbook (QRZ, LoTW, eQSL, Log4OM). Only reads the radio.

    pip install pyserial
    python3 tools/adif.py                      # the only cable (Windows: asks which), to ft8-YYYYMMDD-HHMMSS.adi here
    python3 tools/adif.py COM5 -o log.adi      # PORT as in ferrite_link.py: a device, ble:ID, tcp:HOST:PORT, a name
    python3 tools/adif.py --unfinished         # also the contacts whose last 73 or RR73 never came

The radio doesn't store whether a contact was FT8 or FT4: the dial frequency says it. On 144.460, 1.25 m and 70 cm
both share one dial, so those are written as FT8, and the tool says how many."""
import argparse
import datetime
import os
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ferrite_link as fl  # noqa: E402

FT8_QSO = 18  # link.rs what::FT8_QSO
CONTACT = struct.Struct("<II12s12sBBbb4s4sIHH")  # ft8qso.rs encode_link
NO_RST = -128
# The dials in 10 Hz (ferrite-app's ft8.rs, BANDS and FT4_DIALS): a test compares them with the source
FT8_DIALS = (184_000, 353_100, 357_300, 535_700, 704_100, 707_400, 1_013_600, 1_407_400, 1_810_000, 2_107_400, 2_491_500,
             2_807_400, 5_031_300, 5_032_300, 14_417_400, 14_446_000, 22_217_400, 43_051_000, 43_217_400)
FT4_DIALS = (184_000, 356_800, 357_500, 535_700, 704_750, 704_750, 1_014_000, 1_408_000, 1_810_400, 2_114_000, 2_491_900,
             2_818_000, 5_031_800, 5_031_800, 14_417_000, 14_446_000, 22_217_400, 43_051_000, 43_217_400)
# ADIF's bands, their edges in MHz
BANDS = ((1.8, 2.0, "160m"), (3.5, 4.0, "80m"), (5.06, 5.45, "60m"), (7.0, 7.3, "40m"), (10.1, 10.15, "30m"),
         (14.0, 14.35, "20m"), (18.068, 18.168, "17m"), (21.0, 21.45, "15m"), (24.89, 24.99, "12m"), (28.0, 29.7, "10m"),
         (50.0, 54.0, "6m"), (144.0, 148.0, "2m"), (222.0, 225.0, "1.25m"), (420.0, 450.0, "70cm"))


def contact(rec):
    """One link record as a dict."""
    start, end, mine, peer, stage, doubtful, sent, rcvd, my_grid, grid, freq, tx_hz, rx_hz = CONTACT.unpack(rec)
    s = lambda b: b.rstrip(b"\0").decode("ascii")  # noqa: E731
    return {"start": start, "end": end or start, "mine": s(mine), "call": s(peer), "stage": stage, "unfinished": bool(doubtful),
            "sent": None if sent == NO_RST else sent, "rcvd": None if rcvd == NO_RST else rcvd,
            "my_grid": s(my_grid), "grid": s(grid), "dial": freq, "tx_hz": tx_hz, "rx_hz": rx_hz}


def shared_dial(c):
    """FT8 and FT4 use the same dial there: the record can't say which it was."""
    return c["dial"] in FT8_DIALS and c["dial"] in FT4_DIALS


def fields(c):
    """A contact's ADIF fields, in order."""
    t = lambda s: datetime.datetime.fromtimestamp(s, datetime.timezone.utc)  # noqa: E731
    rst = lambda v: None if v is None else f"{v:+03d}"  # noqa: E731
    mhz = (c["dial"] * 10 + c["tx_hz"]) / 1e6
    ft4 = c["dial"] in FT4_DIALS and c["dial"] not in FT8_DIALS
    out = [
        ("CALL", c["call"]), ("QSO_DATE", f"{t(c['start']):%Y%m%d}"), ("TIME_ON", f"{t(c['start']):%H%M%S}"),
        ("QSO_DATE_OFF", f"{t(c['end']):%Y%m%d}"), ("TIME_OFF", f"{t(c['end']):%H%M%S}"),
        ("BAND", next((b for lo, hi, b in BANDS if lo <= mhz <= hi), None)), ("FREQ", f"{mhz:.6f}"),
        # ADIF 3: FT8 is a mode, FT4 a submode of MFSK
        ("MODE", "MFSK" if ft4 else "FT8"), ("SUBMODE", "FT4" if ft4 else None),
        ("RST_SENT", rst(c["sent"])), ("RST_RCVD", rst(c["rcvd"])),
        ("GRIDSQUARE", c["grid"]), ("STATION_CALLSIGN", c["mine"]), ("MY_GRIDSQUARE", c["my_grid"]),
    ]
    return [(k, v) for k, v in out if v]


def adif(contacts, now=None):
    """The file's text, the oldest contact first."""
    now = now or datetime.datetime.now(datetime.timezone.utc)
    f = lambda k, v: f"<{k}:{len(v)}>{v}"  # noqa: E731
    head = ["VTM Digital: FT8 and FT4 contacts read from the radio",
            f("ADIF_VER", "3.1.4") + " " + f("PROGRAMID", "VTM Digital") + " " + f("CREATED_TIMESTAMP", f"{now:%Y%m%d %H%M%S}"), "<EOH>", ""]
    rows = [" ".join(f(k, v) for k, v in fields(c)) + " <EOR>" for c in sorted(contacts, key=lambda c: c["start"])]
    return "\n".join(head + rows) + "\n"


def port_of(spec, ask=input):
    """PORT as ferrite_link.py takes it. With none on Windows the person picks from the serial ports, even from one: a
    radio's CAT port has the same CH340 as the programming cable, and opening the wrong one can key a transmitter."""
    if spec not in fl.AUTO or sys.platform != "win32" or os.environ.get("FERRITE_PORT"):
        return fl.resolve_port(spec)
    from serial.tools import list_ports
    found = sorted(list_ports.comports(), key=lambda p: p.device)
    if not found:
        raise fl.PortError("no serial port found: plug the programming cable in")
    print("Serial ports:")
    for p in found:
        print(f"  {p.device}  {p.description}")
    print("Unplug any other radio first. Which one is the RT-950 Pro's programming cable?")
    try:
        name = ask("Port (Enter: none): ").strip().upper()
    except EOFError:
        name = ""
    if name not in [p.device.upper() for p in found]:
        raise fl.PortError("no port chosen, nothing opened")
    return name


def read(port, pin=None):
    """Every contact the radio holds."""
    with fl.Radio(port, pin=pin, name=b"adif.py") as r:
        return [contact(rec) for _, rec in r.link.read_many(FT8_QSO)[0]]


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("port", nargs="?", help="a device (COM5), ble:ID, tcp:HOST:PORT or a radio's name; none: the only cable, or on Windows it asks")
    ap.add_argument("-o", "--out", help="the file to write (default: ft8-DATE-TIME.adi here)")
    ap.add_argument("--unfinished", action="store_true", help="also the contacts without a final RR73 or 73")
    ap.add_argument("--pin", help="the radio's PIN, over Bluetooth with a PIN lock on")
    a = ap.parse_args(argv)
    try:
        got = read(port_of(a.port), a.pin)
    except ImportError as e:
        sys.exit(f"{e}: pip install pyserial")
    except (fl.PortError, fl.RadioError, OSError) as e:  # a TimeoutError and pyserial's own are OSErrors
        sys.exit(f"The radio can't be read: {e}")
    keep = [c for c in got if a.unfinished or not c["unfinished"]]
    print(f"{len(got)} contacts in the radio, {len(got) - len(keep)} unfinished and left out")
    if not keep:
        return print("Nothing to write.")
    out = a.out or f"ft8-{datetime.datetime.now():%Y%m%d-%H%M%S}.adi"
    with open(out, "w", encoding="ascii", newline="\r\n") as f:
        f.write(adif(keep))
    print(f"{len(keep)} written to {os.path.abspath(out)}")
    if n := sum(map(shared_dial, keep)):
        print(f"{n} on a frequency FT8 and FT4 share, written as FT8: correct them if they were FT4")


if __name__ == "__main__":
    main()
