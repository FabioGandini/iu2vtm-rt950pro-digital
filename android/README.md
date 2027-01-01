# VTM Digital per Android

*English below.*

App compagna per la Radtel RT-950 Pro con il firmware VTM Digital. Via Bluetooth:

- **Dal vivo**: le stazioni FT8 e FT4 che la radio decodifica, con nazione, distanza, nazioni e locatori nuovi; scelta di banda e modo; risposta a una stazione, CQ e risposte automatiche, con un grande STOP.
- **Registro**: i collegamenti della radio copiati sul telefono, ricerca, ADIF da salvare, condividere o importare (anche quello di FT8CN).
- **Mappa**: collegamenti e stazioni sentite, senza bisogno di internet.
- **Avvisi**: quando ti chiamano e quando compare un CQ da una nazione nuova (o un locatore nuovo).
- **Impostazioni**: locatore (anche dalla posizione del telefono), tono, potenza; il telefono regola l'orologio della radio se non lo fa il GPS.

Non usa internet e non manda dati a nessuno.

## Uso

1. Sulla radio: firmware VTM Digital con FT8 dal telefono, Bluetooth acceso (MENU 0 9 2 1) e, consigliato, il blocco con PIN: senza PIN chiunque sia vicino può collegarsi.
2. Nell'app: Radio, Scegli la radio, "walkie-talkie".
3. Dal vivo, Apri FT8.

La prima trasmissione di ogni collegamento chiede conferma. Se il telefono si allontana, l'app si chiude o il Bluetooth cade, la radio smette di trasmettere da sola entro 8 secondi. Chi tocca PTT, le frecce o EXIT sulla radio riprende subito il comando. Un altro comando FT8 del telefono riparte solo se lo dai tu.

**Mai provata finora su una radio vera**: prime trasmissioni a bassa potenza su carico fittizio. Sotto i 28 MHz serve un filtro passa-basso esterno.

---

Companion app for the Radtel RT-950 Pro with the VTM Digital firmware, over Bluetooth: the live FT8 and FT4 list, answers and CQ with an always visible STOP, the radio's log with ADIF, an offline map, alerts and the FT8 settings. It uses no internet. What the phone starts on air stops by itself within 8 seconds when the phone goes away. Never tried on a real radio yet: first transmissions at low power into a dummy load.

## Build

JDK 21 and the Android SDK (platform 36, build-tools 35.0.0); `local.properties` with `sdk.dir`.

    ./gradlew testDebugUnitTest assembleRelease

The release is signed with this PC's Android debug key. `tools/assets.py` makes `countries.txt` from the firmware's `country.rs` and `world.dat` from Natural Earth's 1:50m countries (public domain).

## Try it without a radio

    cargo test -p ferrite-app ft8_radio_on_tcp -- --ignored --nocapture

runs the firmware's own FT8 and Bluetooth protocol code on a made-up band, on TCP port 7300 (`FT8_PIN=1234` for a PIN lock). The debug app in an emulator offers it as "Simulated radio (PC)". For the Bluetooth side too, a second emulator with the debug app stands in for the radio's module:

    adb -s emulator-5556 shell am start -n it.iu2vtm.digital.debug/it.iu2vtm.digital.radio.FakeModule
