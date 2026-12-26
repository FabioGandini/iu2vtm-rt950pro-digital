"""tools/adif.py: a contact as the radio sends it (ft8qso.rs encode_link) to its ADIF line.

    python3 -m unittest discover -s tools/tests"""
import contextlib
import datetime
import io
import os
import re
import sys
import types
import unittest
from unittest import mock

TOOLS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
sys.path.insert(0, TOOLS)
import adif  # noqa: E402

# encode_link's own bytes: DL1ABC worked by IU2VTM on 28.074, 26 Dec 2026 16:00:15 to 16:01:30, -08 sent, -12 received
REC = bytes.fromhex("8fe42f6bdae42f6b49553256544d000000000000444c314142430000000000000600f8f44a4e34354a4f363268d62a00dc05b004")


class Adif(unittest.TestCase):
    def line(self, **change):
        text = adif.adif([{**adif.contact(REC), **change}])
        found = re.findall(r"<(\w+):(\d+)>([^<]*)", text.split("<EOH>")[1])
        for _, n, v in found:
            self.assertEqual(int(n), len(v.rstrip()), "each length is its value's")
        return {k: v.rstrip() for k, _, v in found}

    def test_a_contact(self):
        self.assertEqual(self.line(), {
            "CALL": "DL1ABC", "QSO_DATE": "20261226", "TIME_ON": "160015", "QSO_DATE_OFF": "20261226", "TIME_OFF": "160130",
            "BAND": "10m", "FREQ": "28.075500", "MODE": "FT8", "RST_SENT": "-08", "RST_RCVD": "-12", "GRIDSQUARE": "JO62",
            "STATION_CALLSIGN": "IU2VTM", "MY_GRIDSQUARE": "JN45"})

    def test_ft4_is_a_submode(self):
        r = self.line(dial=2_818_000)
        self.assertEqual((r["MODE"], r["SUBMODE"], r["BAND"]), ("MFSK", "FT4", "10m"))

    def test_what_is_missing_is_left_out(self):
        r = self.line(grid="", sent=None)
        self.assertFalse({"GRIDSQUARE", "RST_SENT", "SUBMODE"} & set(r))
        self.assertEqual(self.line(sent=0, rcvd=5)["RST_SENT"], "+00")

    def test_oldest_first(self):
        c = adif.contact(REC)
        text = adif.adif([{**c, "call": "NEW", "start": c["start"] + 60}, c], datetime.datetime(2026, 12, 26))
        self.assertLess(text.index("DL1ABC"), text.index("NEW"))
        self.assertEqual(text.count("<EOR>"), 2)

    def test_dials_are_the_firmware_s(self):
        with open(os.path.join(TOOLS, "../crates/ferrite-app/src/ft8.rs"), encoding="utf-8") as f:
            src = f.read()
        num = lambda s: tuple(int(n.replace("_", "")) for n in re.findall(r"\b\d[\d_]{5,}\b", s))  # noqa: E731
        self.assertEqual(num(src.split("pub const BANDS:")[1].split("];")[0]), adif.FT8_DIALS)
        self.assertEqual(num(src.split("const FT4_DIALS:")[1].split("];")[0]), adif.FT4_DIALS)
        for d in {*adif.FT8_DIALS, *adif.FT4_DIALS}:
            self.assertIn("BAND", self.line(dial=d), d)

    def test_windows_never_picks_a_port_itself(self):
        one = types.SimpleNamespace(device="COM3", description="USB-SERIAL CH340")
        lp = types.SimpleNamespace(comports=lambda: [one])
        mods = {"serial": types.ModuleType("serial"), "serial.tools": types.SimpleNamespace(list_ports=lp)}
        with mock.patch.dict(sys.modules, mods), mock.patch.object(sys, "platform", "win32"), \
                mock.patch.dict(os.environ, {"FERRITE_PORT": ""}), contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(adif.port_of(None, lambda _: " com3 "), "COM3")
            for answer in ("", "COM9"):
                with self.assertRaises(adif.fl.PortError):
                    adif.port_of(None, lambda _, a=answer: a)


if __name__ == "__main__":
    unittest.main()
