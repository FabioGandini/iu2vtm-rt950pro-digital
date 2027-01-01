<p align="right"><b>English</b> · <a href="README.it.md">Italiano</a></p>

<p align="center"><img src="images/hero.png" alt="VTM Digital, firmware for the Radtel RT-950 Pro" width="100%"></p>

# VTM Digital · Radtel RT-950 Pro

**FT8, FT4, CW and RTTY on the radio itself**, without a PC or a phone, together with everything [Ferrite v0.9.18](https://github.com/FerriteFW/ferrite) already does. With a **large text** version for those who need it.

**[⬇ Download, large text](download/vtm-digital-rt950pro-xl.ffw)** · [Download, normal text](download/vtm-digital-rt950pro.ffw) · [What it adds](#what-it-adds-to-ferrite) · [Screens](#screens) · [FT8 and FT4](#ft8-and-ft4) · [Android app](#android-app) · [CW](#cw) · [RTTY](#rtty) · [HF stations](#hf-stations) · [Install](#install)

> [!WARNING]
> **Not yet tried on a real radio.** So far it has only passed automatic tests and a simulator. Use it at your own risk, make a full backup first, and make the first transmissions into a dummy load.

> [!NOTE]
> Unofficial build, made from Ferrite and **not supported by the Ferrite project**. Please don't report its problems to them.

## What it adds to Ferrite

|  | Ferrite 0.9.18 | VTM Digital |
|:--|:--|:--|
| **FT8** | – | ✅ receive and transmit, automatic contact |
| **FT4** | – | ✅ receive and transmit |
| **CW on HF** | decoder | ✅ new decoder for weak signals, transmit, ready messages |
| **RTTY on HF** | – | ✅ receive: finds the speed and shift by itself |
| **HF station guide** | – | ✅ who is on the air now, by frequency; `OK` tunes |
| **Waterfall** | redrawn rows | ✅ scrolls smoothly, finer colours, moves with the knob |
| **Low-pass filter notice** | – | ✅ below 28 MHz, where harmonics need an outside filter |
| **CHIRP** | through Ferrite Console | ✅ also a [direct driver](chirp) |
| **Three slots, scan, scope, APRS, satellites, crossband repeater, GPS** | ✅ | ✅ |

In simulated tests the new CW decoder gets about 3 % of the characters wrong with a signal 6–15 dB over the noise; Ferrite's, on the same signals, more than half.

## Screens

Drawn by the firmware itself in the simulator, large text version, with sample data.

<table>
<tr>
<td align="center" valign="top" width="33%"><img src="images/screen-boot.png" width="240" alt="Start-up"><br><b>Start-up</b><br>The bars light up one after another</td>
<td align="center" valign="top" width="33%"><img src="images/screen-home.png" width="240" alt="Home"><br><b>Home</b><br>Three slots together, big frequency</td>
<td align="center" valign="top" width="33%"><img src="images/screen-home-day.png" width="240" alt="Light theme"><br><b>Light theme</b><br>For use in the sun</td>
</tr>
<tr>
<td align="center" valign="top" width="33%"><img src="images/screen-scope.png" width="240" alt="Band scope"><br><b>Band scope</b><br>Bars, waterfall and marker</td>
<td align="center" valign="top" width="33%"><img src="images/screen-hf-am.png" width="240" alt="HF receive"><br><b>HF receive</b><br>AM, SSB and CW</td>
<td align="center" valign="top" width="33%"><img src="images/screen-scan.png" width="240" alt="Scan"><br><b>Scan</b><br>By zone, band or range</td>
</tr>
<tr>
<td align="center" valign="top" width="33%"><img src="images/screen-transmit.png" width="240" alt="Transmit"><br><b>Transmit</b><br>Microphone, time left, battery</td>
<td align="center" valign="top" width="33%"><img src="images/screen-xb-ready.png" width="240" alt="Crossband repeater"><br><b>Crossband repeater</b><br>With the traffic of the last 30 minutes</td>
<td align="center" valign="top" width="33%"><img src="images/screen-sat-pass.png" width="240" alt="Satellites"><br><b>Satellites</b><br>Pass, direction and Doppler</td>
</tr>
</table>

## FT8 and FT4

`MENU` `0` `3` `9`. One screen for both.

<table>
<tr>
<td align="center" valign="top" width="33%"><img src="images/screen-ft8.png" width="240" alt="FT8"><br><b>FT8</b><br>Who calls you is marked in green</td>
<td align="center" valign="top" width="33%"><img src="images/screen-ft4.png" width="240" alt="FT4"><br><b>FT4</b><br><code>#</code> goes from one to the other</td>
<td align="center" valign="top" width="33%"><img src="images/screen-ft8-settings.png" width="240" alt="Settings"><br><b>Settings</b><br>Locator, tone, power, contacts</td>
</tr>
</table>

| Key | What it does |
|:--|:--|
| `▲` / `▼`, knob | choose a line |
| `OK` | answer that station |
| `OK` held | settings |
| `◀` / `▶` | band |
| `#` | FT8 / FT4 |
| `PTT` | call CQ, or stop |
| second `PTT` | level of the automatic contact |
| `1` / `*` | FT8: how it searches the band |
| `0` | clear the list |
| `BACK` | stop, then leave |

The time must be right: the GPS sets it. Receive on all the bands in the list; **transmit only from 18 MHz up**, which is what the transmitter chip can do.

Beside each station is the code of the **country** that issued its call; under the list, for the chosen line, its name, the **distance** and the direction. The distance needs the station's locator and yours (settings or GPS).

The contacts made stay in the radio (`OK` held, `5`). To take them to a logbook, plug in the cable and open `esporta-registro.bat` on Windows (unplug other radios first and choose the cable's port), or run `python3 tools/adif.py`: it writes an **ADIF** file (it needs Python and `pip install pyserial`).

## Android app

**[⬇ Download the app](download/vtm-digital-android.apk)** (Android 8 or later)

<p align="center"><img src="images/app.png" width="720" alt="The app: live list, log and map (in Italian; the app is in English too)"></p>

Over Bluetooth it shows what the radio decodes in FT8 and FT4, with country, distance and what you haven't worked yet. You can **answer and call CQ from the phone**, with a large STOP. It keeps the log and a map, saves and imports **ADIF** (FT8CN's too), and tells you when somebody calls you. It uses no internet.

It needs this firmware from the same page as the app, with the radio's Bluetooth on (`MENU` `0` `9` `2` `1`). Set the radio's **PIN lock** too: without it anyone nearby can connect. If the phone goes away, whatever it started stops within 8 seconds. More in [android](android).

## CW

In HF mode with the CW mode, press `V/M` or `PTT`.

<table>
<tr>
<td align="center" valign="top" width="50%"><img src="images/screen-cw-rx.png" width="240" alt="Receive"><br><b>Receive</b><br>Speed read and distance from the note</td>
<td align="center" valign="top" width="50%"><img src="images/screen-cw-tx.png" width="240" alt="Transmit"><br><b>Transmit</b><br>A ready message going out</td>
</tr>
</table>

| Key | What it does |
|:--|:--|
| `PTT` | the key; with paddles, `PTT` dots and side `PTT` dashes |
| `1` `2` `3` `4` | CQ, call the station, report, 73 |
| `5` | tune onto the signal |
| `6` | type the other callsign, otherwise the last one read after DE |
| `◀` / `▶` | speed |
| `*` | straight key or paddles |
| `#` | power |
| `0` | clear |

## RTTY

Receive only. In HF mode with USB or LSB, press `V/M`.

<table>
<tr>
<td align="center" valign="top" width="100%"><img src="images/screen-rtty.png" width="240" alt="RTTY"><br><b>RTTY</b><br>The text in large letters, the format found above it</td>
</tr>
</table>

| Key | What it does |
|:--|:--|
| knob, `▲` / `▼` | tune, 10 and 100 Hz |
| `◀` / `▶` | automatic, or a fixed speed and shift |
| `*` | USB / LSB, when the text makes no sense |
| `OK` | hold the text still |
| `0` | clear |

## HF stations

In HF mode hold `V/M`, or just press it in AM. Broadcast and utility stations from [EiBi](https://www.eibispace.de)'s schedules, season B26: good **until 28 March 2027**. The clock must be right, or everything is listed.

<table>
<tr>
<td align="center" valign="top" width="100%"><img src="images/screen-stations.png" width="240" alt="On the air now"><br><b>On the air now</b><br>Frequency in kHz, language, until when; the one tuned in green</td>
</tr>
</table>

| Key | What it does |
|:--|:--|
| knob, `▲` / `▼` | choose |
| `OK` | tune it; the list stays |
| `◀` / `▶` | previous and next broadcast band |
| `*` | everything in the schedules, or only what is on the air |

A schedule says who should be transmitting, not that you will hear them.

> [!IMPORTANT]
> Transmit only where your licence lets you. On 17, 15 and 12 m the radio's harmonics were measured too strong: **put a 30 MHz low-pass filter** between radio and antenna. Nobody has published a measurement on 27 MHz, where the European CB standard allows only 4 nW at the second harmonic: use the filter there too. On 10 m it is a good precaution.

## Install

| File | Text |
|:--|:--|
| [`vtm-digital-rt950pro-xl.ffw`](download/vtm-digital-rt950pro-xl.ffw) | **large** |
| [`vtm-digital-rt950pro.ffw`](download/vtm-digital-rt950pro.ffw) | normal |

1. Get [Ferrite Console](https://github.com/FerriteFW/console/releases) and connect the radio with its programming cable.
2. Let Console make its **full backup** and keep that file: it is the way back to the original firmware.
3. Under *Install › Advanced*, or *Firmware Update* if Ferrite is already there, tick *Allow unsigned files* and choose the `.ffw` file.
4. For SSB, CW, FT8 and FT4 on HF the receiver needs its **SSB patch**: Console takes it from your own original Radtel firmware file. Without it HF mode has AM only.

For the **RT-950 Pro** only. The checksums are in [`SHA256SUMS`](download/SHA256SUMS).

**CHIRP:** use [the driver of this firmware](chirp) (*File → Load Module*). The drivers for the original firmware don't work with it.

## Source code

To build: [DEVELOPING.md](DEVELOPING.md); `tools/mkbtf.sh tx xl` for large text, `tools/mkbtf.sh tx` for normal. All of Ferrite's functions are described in [its page](https://github.com/FerriteFW/ferrite).

## Credits

This work stands on that of others:

- [**Ferrite**](https://github.com/FerriteFW/ferrite), by **Alex Harvey** and its contributors: the whole firmware it is built on (v0.9.18, commit `1e48b792`)
- **[BG7NZL](https://github.com/bg7nzl/ferrite)**: FT8 for the RT-950 Pro
- **Kārlis Goba**, [ft8_lib](https://github.com/kgoba/ft8_lib), and **Joe Taylor, Steve Franke, Bill Somerville** and the WSJT-X group: the FT8 and FT4 protocols
- [**Dipole**](https://github.com/marianomd/dipole), by **Mariano Dupont**: the RTTY receiver, the station catalogue and the scrolling waterfall
- [**EiBi**](https://www.eibispace.de), by **Eike Bierwirth**: the HF schedules
- [RAD950](https://github.com/RAD950-Mode/rad950): the measurements behind the filter notice

**All the names, one by one: [CREDITS.md](CREDITS.md).**

Licence: [PolyForm Noncommercial 1.0.0](LICENSE.md), **no commercial use**. Required Notice: Copyright 2026 Alex Harvey (https://ferritefw.dev). The [`chirp`](chirp) folder is GPL v3 or later. The code of this version was written with the help of Claude (Anthropic).

73 de **IU2VTM**
