# Driver CHIRP per Radtel RT-950 Pro con il firmware VTM Digital (da Ferrite).
#
# NON funziona con il firmware originale Radtel: la radio risponde solo se
# parla il "link protocol" versione 1 di Ferrite. Il driver lo controlla prima
# di leggere o scrivere qualsiasi cosa.
#
# Cosa gestisce: i 4000 canali e i nomi delle zone (i "banchi" di CHIRP).
# Cosa non tocca mai: impostazioni, APRS, calibrazione, posizioni dei canali.
#
# This program is free software: you can redistribute it and/or modify
# it under the terms of the GNU General Public License as published by
# the Free Software Foundation, either version 3 of the License, or
# (at your option) any later version.
#
# This program is distributed in the hope that it will be useful,
# but WITHOUT ANY WARRANTY; without even the implied warranty of
# MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
# GNU General Public License for more details.

import logging
import struct
import time

from chirp import chirp_common, directory, errors, memmap
from chirp.settings import (RadioSetting, RadioSettingGroup,
                            RadioSettingValueBoolean, RadioSettingValueList)

LOG = logging.getLogger(__name__)

# ---------------------------------------------------------------- protocollo

PROTOCOL = 1
MODEL_RT950PRO = 1

MSG_HELLO = 0x01
MSG_BEGIN = 0x13
MSG_END = 0x14
MSG_READ_MANY = 0x17
MSG_WRITE_MANY = 0x18
ANSWER = 0x80

WHAT_CHANNEL = 2
WHAT_ZONE = 3

ST_OK, ST_BUSY, ST_INVALID, ST_CANCELLED = 0, 7, 9, 10
STATUS = {
    1: "trama danneggiata", 2: "richiesta sconosciuta",
    3: "argomento non valido", 4: "rifiutato", 5: "non autorizzato",
    7: "radio occupata", 8: "non trovato", 9: "record non valido",
    10: "annullato dalla radio",
}
MAX_PAYLOAD = 240


def crc16(data):
    """CRC-16/CCITT-FALSE"""
    crc = 0xFFFF
    for byte in data:
        crc ^= byte << 8
        for _ in range(8):
            crc = (crc << 1) ^ 0x1021 if crc & 0x8000 else crc << 1
            crc &= 0xFFFF
    return crc


def cobs_encode(data):
    out = bytearray()
    block = bytearray()
    full = False
    for byte in data:
        full = False
        if byte:
            block.append(byte)
            if len(block) == 254:
                out += b"\xff" + block
                block = bytearray()
                full = True
        else:
            out.append(len(block) + 1)
            out += block
            block = bytearray()
    if not full:
        out.append(len(block) + 1)
        out += block
    return bytes(out)


def cobs_decode(data):
    out = bytearray()
    pos = 0
    while pos < len(data):
        code = data[pos]
        if not code or pos + code > len(data):
            raise ValueError("COBS")
        out += data[pos + 1:pos + code]
        pos += code
        if code < 0xFF and pos < len(data):
            out.append(0)
    return bytes(out)


class Link:
    """Una sessione con la radio sul cavo di programmazione"""

    def __init__(self, pipe):
        self.pipe = pipe
        self.seq = 0
        self.buf = bytearray()

    def _send(self, kind, payload):
        self.seq = (self.seq + 1) & 0xFF
        body = bytes([kind, self.seq]) + payload
        body += struct.pack("<H", crc16(body))
        # Lo zero iniziale toglie il cavo al terminale della radio
        self.pipe.write(b"\x00" + cobs_encode(body) + b"\x00")

    def _receive(self, kind, timeout):
        """La risposta (stato, dati), o None se non arriva"""
        end = time.time() + timeout
        while time.time() < end:
            got = self.pipe.read(1)
            if got:
                got += self.pipe.read(self.pipe.in_waiting or 0)
            # nessuna trama e' piu' lunga di cosi': il resto e' disturbo
            self.buf = (self.buf + got)[-4096:]
            while b"\x00" in self.buf:
                raw, _, rest = bytes(self.buf).partition(b"\x00")
                self.buf = bytearray(rest)
                try:
                    body = cobs_decode(raw)
                except ValueError:
                    continue
                if len(body) < 5 or crc16(body[:-2]) != struct.unpack(
                        "<H", body[-2:])[0]:
                    continue
                if body[0] == kind | ANSWER and body[1] == self.seq:
                    return body[2], body[3:-2]
        return None

    def ask(self, kind, payload=b"", timeout=2.0, tries=3):
        """Tutte le richieste usate qui si possono ripetere senza danno"""
        for _ in range(tries):
            try:
                self._send(kind, payload)
                answer = self._receive(kind, timeout)
            except errors.RadioError:
                raise
            except Exception as e:
                raise errors.RadioError("Errore sul cavo: %s" % e)
            if answer is not None:
                return answer
            LOG.warning("Nessuna risposta alla richiesta 0x%02x", kind)
        raise errors.RadioNoResponse()

    def must(self, kind, payload=b""):
        end = time.time() + 5
        while True:
            status, data = self.ask(kind, payload)
            if status == ST_OK:
                return data
            if status != ST_BUSY or time.time() > end:
                raise errors.RadioError(describe(status, data))
            time.sleep(0.05)

    def hello(self):
        """Apre la sessione e controlla che dall'altra parte ci sia il
        firmware giusto. Rende la versione."""
        try:
            self.pipe.write(b"\x03")  # chiude il terminale, se era aperto
            time.sleep(0.3)
            for _ in range(20):
                if not self.pipe.read(256):
                    break
        except Exception as e:
            raise errors.RadioError("Errore sul cavo: %s" % e)
        payload = bytes([PROTOCOL]) + bytes(8) + b"CHIRP"
        try:
            status, data = self.ask(MSG_HELLO, payload, timeout=1.5)
        except errors.RadioNoResponse:
            raise errors.RadioError(
                "La radio non risponde. Controlla cavo e porta. Questo "
                "driver funziona solo con il firmware VTM Digital (base "
                "Ferrite), non con quello originale Radtel.")
        if status != ST_OK or len(data) < 4:
            raise errors.RadioError(describe(status, data))
        if data[0] != PROTOCOL:
            raise errors.RadioError(
                "Il firmware usa il protocollo %i, il driver il %i" % (
                    data[0], PROTOCOL))
        size = data[3]
        version = data[4:4 + size].decode("ascii", "replace")
        # build, funzioni, 2 byte di layout, 4 di generazione, poi il modello
        rest = data[4 + size + 8:]
        model = rest[0] if rest else MODEL_RT950PRO
        if model != MODEL_RT950PRO:
            raise errors.RadioError(
                "Questa radio non e' una RT-950 Pro (modello %i)" % model)
        LOG.info("Firmware %s", version)
        return version

    def read_many(self, what, count, progress=None):
        """Tutti i record presenti: {indice: record}"""
        out = {}
        first = 0
        while first < count:
            data = self.must(MSG_READ_MANY, struct.pack(
                "<BHH", what, first, count - first))
            following = struct.unpack("<H", data[:2])[0]
            pos = 2
            while pos + 3 <= len(data):
                index, size = struct.unpack("<HB", data[pos:pos + 3])
                out[index] = bytes(data[pos + 3:pos + 3 + size])
                pos += 3 + size
            if following <= first:
                break
            first = following
            if progress:
                progress(first)
        return out

    def write_many(self, what, records, progress=None):
        """Scrive [(indice, record)], in ordine; record vuoto = cancella"""
        done = 0
        busy_since = None
        while done < len(records):
            frame = bytes([what])
            count = 0
            for index, record in records[done:]:
                item = struct.pack("<HB", index, len(record)) + record
                if len(frame) + len(item) > MAX_PAYLOAD:
                    break
                frame += item
                count += 1
            status, data = self.ask(MSG_WRITE_MANY, frame, timeout=4.0)
            applied = data[0] if data else 0
            if status == ST_OK:
                applied = applied or count
            done += applied
            if applied:
                busy_since = None
                if progress:
                    progress(done)
            if status == ST_OK:
                continue
            if status == ST_BUSY:
                busy_since = busy_since or time.time()
                if time.time() - busy_since < 8:
                    time.sleep(0.05)
                    continue
            index = records[min(done, len(records) - 1)][0]
            label = "Canale" if what == WHAT_CHANNEL else "Zona"
            text = describe(status, data[1:])
            if status == ST_BUSY:
                text += " (se il canale e' aperto in modifica, esci)"
            raise errors.RadioError("%s %i: %s. Scritti %i su %i." % (
                label, index + 1, text, done, len(records)))


def describe(status, data=b""):
    text = STATUS.get(status, "errore %i" % status)
    if status == ST_INVALID and data:
        text += " (%s)" % data.decode("ascii", "replace")
    return text


# -------------------------------------------------------------------- record

NCHAN = 4000
NZONE = 512
ZONE_CAP = 256
NO_ZONE = 0xFFFF

# numero, zona, frequenza (10 Hz), nome, modo, stretto, tono rx, tono tx,
# spostamento, potenza, passo, squelch, occupato, inversione, flag, toni
CHAN = struct.Struct("<HHI16sBBHHiBBBBBBB")
F_NUM, F_ZONE, F_RX, F_NAME, F_MODE, F_NARROW, F_RXTONE, F_TXTONE, \
    F_OFFSET, F_POWER, F_STEP, F_SQUELCH, F_BUSY, F_SWAP, F_FLAGS, \
    F_TONES = range(16)
# bit del byte "inversione"
SWAP_REVERSE = 1
SWAP_SPLIT = 2

ZONE_LEN = 26
# in "scansiona tutto", visibile, per distanza, ripresa, attesa, riserva,
# due canali prioritari (nessuno)
ZONE_DEFAULTS = bytes([1, 1, 0, 0, 255, 0]) + b"\xff" * 4

FLAG_SKIP = 0x01
FLAG_APRS = 0x02
FLAG_RX_ONLY = 0x04
FLAG_HIDDEN = 0x40
FLAG_PRIORITY = 0x80

MODES = ["FM", "NFM", "AM", "USB", "LSB", "CW", "WFM", "NAM"]
NARROW = ("NFM", "NAM")
STEPS = [0.01, 0.05, 0.1, 0.5, 1.0, 2.5, 5.0, 6.25, 8.33, 10.0, 12.5, 25.0,
         50.0, 100.0]
NAME_CHARS = (chirp_common.CHARSET_ALPHANUMERIC.replace(" ", "") +
              " -./_#+&()'!")
SQ_GLOBAL = 10
DCS_FLAG = 0x8000
DCS_INV = 0x4000

MHZ = 1000000
HF_TOP = 64 * MHZ
HF_CHIP1 = 18 * MHZ
SSB_TOP = 30 * MHZ
BANDS = [(150000, 630 * MHZ + 10), (756 * MHZ, 1300 * MHZ + 10)]

# I watt servono a CHIRP solo per abbinare i livelli quando importa canali
# da un'altra radio: la potenza vera dipende dalla banda.
POWER = [chirp_common.PowerLevel("High", watts=10),
         chirp_common.PowerLevel("Mid", watts=5),
         chirp_common.PowerLevel("Low", watts=1)]

SQUELCH = ["Globale"] + [str(x) for x in range(10)]
END_TONES = ["Globale", "No", "Beep", "Due toni su", "Due toni giu",
             "Chirp", "Quindar"]
TAILS = ["Globale", "No", "Si"]

# ------------------------------------------------------------ immagine .img

MAGIC = b"RT950DIGI\x01"
HEADER = 32
CH_SLOT = 1 + CHAN.size         # 1 = presente, poi il record
ZN_SLOT = 1 + ZONE_LEN
CH_BASE = HEADER
ZN_BASE = CH_BASE + NCHAN * CH_SLOT
MEMSIZE = ZN_BASE + NZONE * ZN_SLOT


def tone_decode(word):
    if not word:
        return "", None, None
    if word & DCS_FLAG:
        code = word & 0x1FF
        return ("DTCS", int("%o" % code), "R" if word & DCS_INV else "N")
    return "Tone", word / 10.0, None


def tone_encode(spec):
    mode, value, pol = spec
    if mode == "Tone":
        return int(round(value * 10))
    if mode == "DTCS":
        return DCS_FLAG | (DCS_INV if pol == "R" else 0) | int(
            "%03i" % value, 8)
    return 0


def clean_name(name, size=16):
    name = "".join(c if c in NAME_CHARS else "-" for c in name)
    return name[:size].rstrip()


def tone_fields(mem):
    """Solo i campi dei toni che contano davvero per la radio"""
    return tuple(tone_encode(x) for x in chirp_common.split_tone_encode(mem))


class Zone(chirp_common.NamedBank):
    def get_name(self):
        return self._model.zone_name(self.index)

    def set_name(self, name):
        self._model.set_zone_name(self.index, name)


class ZoneModel(chirp_common.BankModel):
    """Le zone della radio: ogni canale sta in una zona o in nessuna"""

    def __init__(self, radio):
        super().__init__(radio, name="Zone")

    def zone_name(self, index):
        record = self._radio.raw_zone(index)
        if record is None:
            return "Zona %i" % (index + 1)
        return record[:16].split(b"\x00")[0].decode("ascii", "replace")

    def set_zone_name(self, index, name):
        self._radio.set_zone_name(index, name)

    def get_num_mappings(self):
        # Un po' di zone libere oltre a quelle usate: 512 colonne
        # renderebbero la scheda inutilizzabile
        return self._radio.zone_count

    def get_mappings(self):
        out = []
        for i in range(self.get_num_mappings()):
            zone = Zone(self, i + 1, "")
            zone.index = i
            out.append(zone)
        return out

    def add_memory_to_mapping(self, memory, mapping):
        self._radio.set_channel_zone(memory.number, mapping.index)

    def remove_memory_from_mapping(self, memory, mapping):
        if self._radio.channel_zone(memory.number) != mapping.index:
            raise Exception("Il canale %i non e' in questa zona" %
                            memory.number)
        self._radio.set_channel_zone(memory.number, NO_ZONE)

    def get_mapping_memories(self, mapping):
        return [self._radio.get_memory(n)
                for n in self._radio.channels_in(mapping.index)]

    def get_memory_mappings(self, memory):
        zone = self._radio.channel_zone(memory.number)
        return [m for m in self.get_mappings() if m.index == zone]


@directory.register
class RT950ProDigitale(chirp_common.CloneModeRadio):
    """Radtel RT-950 Pro, firmware VTM Digital su base Ferrite"""
    VENDOR = "Radtel"
    MODEL = "RT-950 Pro VTM Digital"
    BAUD_RATE = 115200
    NEEDS_COMPAT_SERIAL = False
    _memsize = MEMSIZE

    @classmethod
    def get_prompts(cls):
        rp = chirp_common.RadioPrompts()
        rp.experimental = (
            "Driver per la RT-950 Pro con il firmware VTM Digital (base "
            "Ferrite). NON funziona con il firmware originale Radtel.\n\n"
            "Prima di scrivere: leggi la radio e salva il file .img, cosi' "
            "puoi sempre tornare indietro.")
        rp.pre_download = (
            "1. Accendi la radio sulla schermata principale.\n"
            "2. Collega il cavo di programmazione.\n"
            "3. Premi OK.")
        rp.pre_upload = (
            "La radio diventera' uguale a questa tabella: i canali che qui "
            "sono vuoti vengono cancellati anche dalla radio.\n\n"
            "1. Accendi la radio sulla schermata principale.\n"
            "2. Collega il cavo di programmazione.\n"
            "3. Premi OK.")
        return rp

    def get_features(self):
        rf = chirp_common.RadioFeatures()
        rf.memory_bounds = (1, NCHAN)
        rf.has_bank = True
        rf.has_bank_names = True
        rf.has_bank_index = False
        rf.has_settings = False
        rf.has_ctone = True
        rf.has_cross = True
        rf.has_rx_dtcs = True
        rf.has_dtcs_polarity = True
        rf.has_tuning_step = True
        rf.has_nostep_tuning = True
        rf.has_name = True
        rf.can_odd_split = True
        rf.valid_name_length = 16
        rf.valid_characters = NAME_CHARS
        rf.valid_modes = list(MODES)
        rf.valid_tmodes = ["", "Tone", "TSQL", "DTCS", "Cross"]
        # "Tone->" e' la stessa cosa di "Tone"
        rf.valid_cross_modes = [x for x in chirp_common.CROSS_MODES
                                if x != "Tone->"]
        tones, codes = self._odd_tones()
        rf.valid_tones = sorted(set(chirp_common.TONES) | tones)
        rf.valid_dtcs_codes = sorted(set(chirp_common.DTCS_CODES) | codes)
        rf.valid_duplexes = ["", "-", "+", "split", "off"]
        rf.valid_skips = ["", "S", "P"]
        rf.valid_power_levels = list(POWER)
        rf.valid_tuning_steps = list(STEPS)
        rf.valid_bands = list(BANDS)
        return rf

    # ---- immagine

    def process_mmap(self):
        data = self._mmap.get_packed()
        if len(data) != MEMSIZE or not data.startswith(MAGIC):
            raise errors.ImageDetectFailed(
                "Il file non e' un'immagine di questo driver")
        self._odd = None
        # fisso finche' la tabella e' aperta: la scheda conta le colonne
        self.zone_count = min(NZONE, max(16, self.last_zone() + 9))

    def _odd_tones(self):
        """Toni fuori elenco impostati a mano sulla radio: vanno accettati"""
        if self._mmap is None:
            return set(), set()
        if getattr(self, "_odd", None) is None:
            self._odd = (set(), set())
            for index in range(NCHAN):
                raw = self._raw(index)
                if raw is not None:
                    self._note_tones(raw)
        return self._odd

    def _note_tones(self, record):
        for word in struct.unpack("<HH", record[26:30]):
            mode, value, _pol = tone_decode(word)
            if mode == "Tone":
                self._odd[0].add(value)
            elif mode == "DTCS":
                self._odd[1].add(value)

    def _raw(self, index):
        pos = CH_BASE + index * CH_SLOT
        if self._mmap.get(pos, 1) != b"\x01":
            return None
        return bytes(self._mmap.get(pos + 1, CHAN.size))

    def _put_raw(self, index, record):
        pos = CH_BASE + index * CH_SLOT
        if record is None:
            self._mmap.set(pos, bytes(CH_SLOT))
        else:
            self._mmap.set(pos, b"\x01" + record)
            if getattr(self, "_odd", None) is not None:
                self._note_tones(record)

    def raw_zone(self, index):
        pos = ZN_BASE + index * ZN_SLOT
        if self._mmap.get(pos, 1) != b"\x01":
            return None
        return bytes(self._mmap.get(pos + 1, ZONE_LEN))

    def _put_zone(self, index, record):
        self._mmap.set(ZN_BASE + index * ZN_SLOT, b"\x01" + record)

    def last_zone(self):
        """L'ultima zona esistente, -1 se non ce ne sono"""
        for i in reversed(range(NZONE)):
            if self.raw_zone(i) is not None:
                return i
        return -1

    def _make_zone(self, index):
        """La radio crea le zone in fila: anche quelle prima devono esserci"""
        for i in range(index + 1):
            if self.raw_zone(i) is None:
                name = ("Zona %i" % (i + 1)).encode()
                self._put_zone(i, name.ljust(16, b"\x00") + ZONE_DEFAULTS)

    def set_zone_name(self, index, name):
        name = clean_name(name)
        if not name:
            return  # la radio non accetta zone senza nome
        self._make_zone(index)
        self._put_zone(index, name.encode().ljust(16, b"\x00") +
                       self.raw_zone(index)[16:])

    def channel_zone(self, number):
        raw = self._raw(number - 1)
        return NO_ZONE if raw is None else struct.unpack("<H", raw[2:4])[0]

    def channels_in(self, zone):
        table = self._mmap.get(CH_BASE, NCHAN * CH_SLOT)
        want = struct.pack("<H", zone)
        return [i + 1 for i in range(NCHAN)
                if table[i * CH_SLOT] == 1 and
                table[i * CH_SLOT + 3:i * CH_SLOT + 5] == want]

    def set_channel_zone(self, number, zone):
        raw = self._raw(number - 1)
        if raw is None:
            raise Exception("Il canale %i e' vuoto" % number)
        if zone != NO_ZONE and self.channel_zone(number) != zone:
            if len(self.channels_in(zone)) >= ZONE_CAP:
                raise Exception("La zona e' piena: %i canali al massimo" %
                                ZONE_CAP)
            self._make_zone(zone)
        self._put_raw(number - 1, raw[:2] + struct.pack("<H", zone) + raw[4:])

    def get_bank_model(self):
        return ZoneModel(self)

    # ---- cavo

    def _progress(self, message, maximum):
        status = chirp_common.Status()
        status.msg = message
        status.max = maximum

        def update(current):
            status.cur = min(current, maximum)
            self.status_fn(status)
        update(0)
        return update

    def _read_radio(self, link, message):
        zones = link.read_many(WHAT_ZONE, NZONE)
        chans = link.read_many(WHAT_CHANNEL, NCHAN,
                               self._progress(message, NCHAN))
        for index, record in chans.items():
            if len(record) != CHAN.size:
                raise errors.RadioError(
                    "Il canale %i ha un formato diverso (%i byte invece di "
                    "%i): serve un driver aggiornato per questo firmware" % (
                        index + 1, len(record), CHAN.size))
        for index, record in zones.items():
            if len(record) != ZONE_LEN:
                raise errors.RadioError(
                    "Le zone hanno un formato diverso: serve un driver "
                    "aggiornato per questo firmware")
        return zones, chans

    def sync_in(self):
        link = Link(self.pipe)
        version = link.hello()
        zones, chans = self._read_radio(link, "Lettura dei canali")
        image = bytearray(MEMSIZE)
        image[0:len(MAGIC)] = MAGIC
        tag = version.encode("ascii", "replace")[:HEADER - 12]
        image[12:12 + len(tag)] = tag
        self._mmap = memmap.MemoryMapBytes(bytes(image))
        for index, record in zones.items():
            self._put_zone(index, record)
        for index, record in chans.items():
            self._put_raw(index, record)
        self.process_mmap()

    def _wanted(self):
        zones = {i: z for i, z in ((i, self.raw_zone(i))
                                   for i in range(NZONE)) if z is not None}
        chans = {i: c for i, c in ((i, self._raw(i))
                                   for i in range(NCHAN)) if c is not None}
        return zones, chans

    def sync_out(self):
        zones, chans = self._wanted()
        self._check(zones, chans)
        link = Link(self.pipe)
        link.hello()
        old_zones, old_chans = self._read_radio(
            link, "Confronto con la radio")

        put_zones = [(i, z) for i, z in sorted(zones.items())
                     if old_zones.get(i) != z]
        gone = [(i, b"") for i in sorted(old_chans) if i not in chans]
        put = [(i, c) for i, c in sorted(chans.items())
               if old_chans.get(i) != c]

        # Una zona tiene 256 canali anche a meta' del lavoro: se spostandoli
        # si passerebbe il limite, prima si tolgono quelli che escono.
        members = {}
        for i, c in list(chans.items()) + list(old_chans.items()):
            members.setdefault(c[2:4], set()).add(i)
        crowded = {z for z, m in members.items()
                   if z != b"\xff\xff" and len(m) > ZONE_CAP}
        leaving = [(i, old_chans[i][:2] + b"\xff\xff" + old_chans[i][4:])
                   for i, c in put
                   if i in old_chans and old_chans[i][2:4] in crowded and
                   old_chans[i][2:4] != c[2:4]]

        total = len(put_zones) + len(gone) + len(leaving) + len(put)
        LOG.info("Da scrivere: %i zone, %i canali; da cancellare: %i",
                 len(put_zones), len(put), len(gone))
        if not total:
            self._progress("La radio e' gia' uguale", 1)(1)
            return

        link.must(MSG_BEGIN, struct.pack("<H", total))
        try:
            if put_zones:
                link.write_many(WHAT_ZONE, put_zones)
            changes = gone + leaving + put
            if changes:
                link.write_many(WHAT_CHANNEL, changes, self._progress(
                    "Scrittura dei canali", len(changes)))
        finally:
            try:
                link.must(MSG_END)
            except errors.RadioError as e:
                LOG.error("Chiusura della sessione: %s", e)

        new_zones, new_chans = self._read_radio(link, "Verifica")
        wrong = [i + 1 for i in range(NCHAN)
                 if new_chans.get(i) != chans.get(i)]
        wrong_zones = [i + 1 for i, z in zones.items()
                       if new_zones.get(i) != z]
        if wrong or wrong_zones:
            raise errors.RadioError(
                "Verifica non riuscita. Canali diversi: %s. Zone diverse: "
                "%s." % (", ".join(str(x) for x in wrong[:20]) or "nessuno",
                         ", ".join(str(x) for x in wrong_zones[:20]) or
                         "nessuna"))

    def _check(self, zones, chans):
        """Quello che la radio rifiuterebbe, prima di toccarla"""
        count = {}
        for index, record in chans.items():
            zone = struct.unpack("<H", record[2:4])[0]
            if zone != NO_ZONE:
                count[zone] = count.get(zone, 0) + 1
                if zone not in zones:
                    raise errors.RadioError(
                        "Il canale %i e' in una zona che non esiste" %
                        (index + 1))
            problem = self._refusal(record)
            if problem:
                raise errors.RadioError("Canale %i: %s" % (
                    index + 1, problem))
        for zone, members in count.items():
            if members > ZONE_CAP:
                raise errors.RadioError(
                    "La zona %i ha %i canali: il massimo e' %i" % (
                        zone + 1, members, ZONE_CAP))

    # ---- canali

    @staticmethod
    def _refusal(record):
        """Il motivo per cui la radio rifiuterebbe il record, o None: sono
        le stesse regole del suo editor dei canali"""
        f = CHAN.unpack(record)
        freq, mode, offset = f[F_RX] * 10, MODES[f[F_MODE]], f[F_OFFSET] * 10
        split = f[F_SWAP] & SWAP_SPLIT
        apart = bool(offset or split)
        tx = offset if split else freq + offset
        if f[F_SWAP] & SWAP_REVERSE:
            sides = (tx, freq)
        else:
            sides = (freq, tx)
        if freq < HF_TOP:
            ok = (mode == "AM" or
                  (mode in ("USB", "LSB", "CW") and freq < SSB_TOP) or
                  (mode in ("FM", "NFM") and freq >= HF_CHIP1))
            if not ok:
                return ("sotto 64 MHz si usano AM, USB, LSB e CW (questi tre "
                        "fino a 30 MHz), FM e NFM da 18 MHz")
            if apart and freq < HF_CHIP1:
                return "sotto 18 MHz il canale deve essere simplex"
            if apart and not all(HF_CHIP1 <= x < HF_TOP for x in sides):
                return "la trasmissione deve restare tra 18 e 64 MHz"
            return None
        if mode in ("USB", "LSB", "CW"):
            return "USB, LSB e CW esistono solo sotto 30 MHz"
        if apart and (tx < HF_TOP or
                      not HF_TOP <= sides[1] < 1000 * MHZ):
            return "la trasmissione deve restare tra 64 e 1000 MHz"
        return None

    def validate_memory(self, mem):
        msgs = super().validate_memory(mem)
        if not mem.empty:
            problem = self._refusal(self._encode(mem))
            if problem:
                msgs.append(chirp_common.ValidationError(problem))
            for tone in tone_fields(mem):
                if tone and not tone & DCS_FLAG and not 600 <= tone <= 2600:
                    msgs.append(chirp_common.ValidationError(
                        "tono CTCSS tra 60,0 e 260,0 Hz"))
        return msgs

    def get_raw_memory(self, number):
        raw = self._raw(number - 1)
        return "vuoto" if raw is None else repr(CHAN.unpack(raw))

    @staticmethod
    def _extra(f):
        group = RadioSettingGroup("Extra", "extra")
        flags = f[F_FLAGS]

        def onoff(name, label, value):
            group.append(RadioSetting(
                name, label, RadioSettingValueBoolean(bool(value))))

        def choice(name, label, options, index):
            if index >= len(options):
                index = 0
            group.append(RadioSetting(name, label, RadioSettingValueList(
                options, current_index=index)))

        squelch = f[F_SQUELCH]
        choice("squelch", "Squelch", SQUELCH,
               0 if squelch >= SQ_GLOBAL else squelch + 1)
        onoff("busy", "Non trasmette se occupato", f[F_BUSY])
        onoff("reverse", "Reverse", f[F_SWAP] & SWAP_REVERSE)
        onoff("hidden", "Nascosto", flags & FLAG_HIDDEN)
        onoff("aprs", "APRS", flags & FLAG_APRS)
        choice("endtone", "Tono di fine", END_TONES, f[F_TONES] & 7)
        choice("tail", "Elimina coda", TAILS, f[F_TONES] >> 3 & 3)
        return group

    @staticmethod
    def _blank(index):
        return [index, NO_ZONE, 0, b"", 0, 0, 0, 0, 0, 2, 10, SQ_GLOBAL,
                0, 0, 0, 0]

    @staticmethod
    def _decode_tones(mem, f):
        tx, rx = tone_decode(f[F_TXTONE]), tone_decode(f[F_RXTONE])
        if tx[0] == rx[0] == "DTCS" and tx[1] == rx[1]:
            # la polarita' puo' essere diversa nei due versi
            mem.tmode = "DTCS"
            mem.dtcs = tx[1]
            mem.dtcs_polarity = tx[2] + rx[2]
        else:
            chirp_common.split_tone_decode(mem, tx, rx)

    def get_memory(self, number):
        mem = chirp_common.Memory(number)
        raw = self._raw(number - 1)
        if raw is None:
            mem.empty = True
            mem.extra = self._extra(self._blank(number - 1))
            return mem
        f = CHAN.unpack(raw)
        mem.freq = f[F_RX] * 10
        mem.name = f[F_NAME].split(b"\x00")[0].decode("ascii", "replace")
        mem.mode = MODES[f[F_MODE]] if f[F_MODE] < len(MODES) else "FM"
        mem.tuning_step = STEPS[f[F_STEP]] if f[F_STEP] < len(STEPS) else 12.5
        mem.power = POWER[2 - min(f[F_POWER], 2)]
        self._decode_tones(mem, f)

        flags = f[F_FLAGS]
        offset = f[F_OFFSET]
        if flags & FLAG_RX_ONLY:
            mem.duplex, mem.offset = "off", 0
        elif f[F_SWAP] & SWAP_SPLIT:
            mem.duplex, mem.offset = "split", max(offset, 0) * 10
        elif offset:
            mem.duplex = "+" if offset > 0 else "-"
            mem.offset = abs(offset) * 10
        else:
            mem.duplex, mem.offset = "", 0
        if flags & FLAG_PRIORITY:
            mem.skip = "P"
        elif flags & FLAG_SKIP:
            mem.skip = "S"
        mem.extra = self._extra(f)
        return mem

    def set_memory(self, mem):
        self._put_raw(mem.number - 1,
                      None if mem.empty else self._encode(mem))

    def _encode(self, mem):
        """Il record per la radio; cio' che CHIRP non mostra resta com'era"""
        index = mem.number - 1
        raw = self._raw(index)
        old = None
        if raw is None:
            f = self._blank(index)
        else:
            f = list(CHAN.unpack(raw))
            old = self.get_memory(mem.number)

        # La radio lavora a passi di 10 Hz
        f[F_NUM] = index
        f[F_RX] = int(round(mem.freq / 10.0))
        f[F_NAME] = clean_name(mem.name).encode()
        mode = mem.mode if mem.mode in MODES else "FM"
        f[F_MODE] = MODES.index(mode)
        f[F_NARROW] = int(mode in NARROW)
        if mem.tuning_step in STEPS:
            f[F_STEP] = STEPS.index(mem.tuning_step)
        if mem.power is None:
            f[F_POWER] = f[F_POWER] if old else 2
        else:
            nearest = min(range(3),
                          key=lambda i: abs(float(POWER[i]) -
                                            float(mem.power)))
            f[F_POWER] = 2 - nearest
        f[F_TXTONE], f[F_RXTONE] = tone_fields(mem)

        flags = f[F_FLAGS] & ~(FLAG_RX_ONLY | FLAG_SKIP | FLAG_PRIORITY)
        if mem.duplex == "off":
            # lo spostamento gia' in memoria resta, per quando si riattiva
            flags |= FLAG_RX_ONLY
            if old is None:
                f[F_OFFSET] = 0
        else:
            amount = int(round((mem.offset or 0) / 10.0))
            f[F_SWAP] &= ~SWAP_SPLIT
            if mem.duplex == "split" and amount > 0:
                f[F_SWAP] |= SWAP_SPLIT
            f[F_OFFSET] = {"+": amount, "-": -amount,
                           "split": amount}.get(mem.duplex, 0)
        if mem.skip == "P":
            flags |= FLAG_PRIORITY
        elif mem.skip == "S":
            flags |= FLAG_SKIP

        for setting in mem.extra or []:
            name = setting.get_name()
            value = setting.value
            if name == "squelch":
                choice = SQUELCH.index(str(value))
                f[F_SQUELCH] = choice - 1 if choice else SQ_GLOBAL
            elif name == "busy":
                f[F_BUSY] = int(bool(value))
            elif name == "reverse":
                f[F_SWAP] = f[F_SWAP] & ~SWAP_REVERSE | int(bool(value))
            elif name == "hidden":
                flags = flags & ~FLAG_HIDDEN | FLAG_HIDDEN * bool(value)
            elif name == "aprs":
                flags = flags & ~FLAG_APRS | FLAG_APRS * bool(value)
            elif name == "endtone":
                f[F_TONES] = f[F_TONES] & ~7 | END_TONES.index(str(value))
            elif name == "tail":
                f[F_TONES] = f[F_TONES] & 7 | TAILS.index(str(value)) << 3
        f[F_FLAGS] = flags
        record = CHAN.pack(*f)
        if mem.duplex == "off" and self._refusal(record):
            # lo spostamento rimasto non va piu' bene con questi valori
            f[F_OFFSET] = 0
            f[F_SWAP] &= ~SWAP_SPLIT
            record = CHAN.pack(*f)
        return record
