<p align="right"><a href="README.md">English</a> · <b>Italiano</b></p>

<p align="center"><img src="images/hero.png" alt="VTM Digital, firmware per Radtel RT-950 Pro" width="100%"></p>

# VTM Digital · Radtel RT-950 Pro

**FT8, FT4, CW e RTTY direttamente sulla radio**, senza PC né telefono, insieme a tutto quello che [Ferrite v0.9.18](https://github.com/FerriteFW/ferrite) fa già. Con una versione a **testo grande** per chi ne ha bisogno.

**[⬇ Scarica, testo grande](download/vtm-digital-rt950pro-xl.ffw)** · [Scarica, testo normale](download/vtm-digital-rt950pro.ffw) · [Novità](#cosa-aggiunge-a-ferrite) · [Schermate](#schermate) · [FT8 e FT4](#ft8-e-ft4) · [App Android](#app-android) · [CW](#cw) · [RTTY](#rtty) · [Stazioni HF](#stazioni-hf) · [Installazione](#installazione)

> [!WARNING]
> **Non ancora provato su una radio vera.** Finora ha superato solo test automatici e simulatore. Usalo a tuo rischio, fai prima un backup completo e le prime trasmissioni su un carico fittizio.

> [!NOTE]
> Versione non ufficiale, ricavata da Ferrite e **non supportata dal progetto Ferrite**. Non segnalare a loro i suoi problemi.

## Cosa aggiunge a Ferrite

|  | Ferrite 0.9.18 | VTM Digital |
|:--|:--|:--|
| **FT8** | – | ✅ ricezione e trasmissione, collegamento automatico |
| **FT4** | – | ✅ ricezione e trasmissione |
| **CW in HF** | decodifica | ✅ nuova decodifica per segnali deboli, trasmissione, messaggi pronti |
| **RTTY in HF** | – | ✅ ricezione: trova da sola velocità e shift |
| **Guida alle stazioni HF** | – | ✅ chi è in onda adesso, per frequenza; `OK` la sintonizza |
| **Cascata** | righe ridisegnate | ✅ scorre in modo fluido, colori più fini, segue la manopola |
| **Avviso filtro passa-basso** | – | ✅ sotto 28 MHz, dove le armoniche richiedono un filtro esterno |
| **CHIRP** | tramite Ferrite Console | ✅ anche con [driver diretto](chirp) |
| **Tre slot, scansione, spettro, APRS, satelliti, ponte crossband, GPS** | ✅ | ✅ |

Nelle prove simulate la nuova decodifica CW sbaglia circa il 3 % dei caratteri con un segnale 6–15 dB sopra il rumore; quella di Ferrite, sugli stessi segnali, più della metà.

## Schermate

Disegnate dal firmware stesso nel simulatore, versione a testo grande, con dati di esempio.

<table>
<tr>
<td align="center" valign="top" width="33%"><img src="images/screen-boot.png" width="240" alt="Accensione"><br><b>Accensione</b><br>Le barre si accendono una dopo l’altra</td>
<td align="center" valign="top" width="33%"><img src="images/screen-home.png" width="240" alt="Principale"><br><b>Principale</b><br>Tre slot insieme, frequenza grande</td>
<td align="center" valign="top" width="33%"><img src="images/screen-home-day.png" width="240" alt="Tema chiaro"><br><b>Tema chiaro</b><br>Per l’uso al sole</td>
</tr>
<tr>
<td align="center" valign="top" width="33%"><img src="images/screen-scope.png" width="240" alt="Spettro"><br><b>Spettro</b><br>Barre, cascata e marcatore</td>
<td align="center" valign="top" width="33%"><img src="images/screen-hf-am.png" width="240" alt="Ricezione HF"><br><b>Ricezione HF</b><br>AM, SSB e CW</td>
<td align="center" valign="top" width="33%"><img src="images/screen-scan.png" width="240" alt="Scansione"><br><b>Scansione</b><br>Per zona, banda o intervallo</td>
</tr>
<tr>
<td align="center" valign="top" width="33%"><img src="images/screen-transmit.png" width="240" alt="Trasmissione"><br><b>Trasmissione</b><br>Microfono, tempo rimasto, batteria</td>
<td align="center" valign="top" width="33%"><img src="images/screen-xb-ready.png" width="240" alt="Ponte crossband"><br><b>Ponte crossband</b><br>Con il traffico degli ultimi 30 minuti</td>
<td align="center" valign="top" width="33%"><img src="images/screen-sat-pass.png" width="240" alt="Satelliti"><br><b>Satelliti</b><br>Passaggio, direzione e Doppler</td>
</tr>
</table>

## FT8 e FT4

`MENU` `0` `3` `9`. Una sola schermata per tutti e due.

<table>
<tr>
<td align="center" valign="top" width="33%"><img src="images/screen-ft8.png" width="240" alt="FT8"><br><b>FT8</b><br>Chi ti chiama è segnato in verde</td>
<td align="center" valign="top" width="33%"><img src="images/screen-ft4.png" width="240" alt="FT4"><br><b>FT4</b><br><code>#</code> passa dall’uno all’altro</td>
<td align="center" valign="top" width="33%"><img src="images/screen-ft8-settings.png" width="240" alt="Impostazioni"><br><b>Impostazioni</b><br>Locatore, tono, potenza, collegamenti</td>
</tr>
</table>

| Tasto | Cosa fa |
|:--|:--|
| `▲` / `▼`, manopola | sceglie una riga |
| `OK` | risponde a quella stazione |
| `OK` tenuto | impostazioni |
| `◀` / `▶` | banda |
| `#` | FT8 / FT4 |
| `PTT` | chiama CQ, oppure ferma |
| secondo `PTT` | livello del collegamento automatico |
| `1` / `*` | FT8: come cerca nella banda |
| `0` | svuota la lista |
| `BACK` | ferma, poi esce |

L’ora deve essere giusta: la imposta il GPS. Riceve su tutte le bande dell’elenco; **trasmette solo da 18 MHz in su**, cioè dove arriva il chip di trasmissione.

Accanto a ogni stazione c’è la sigla del **paese** che ha rilasciato il nominativo; sotto la lista, per la riga scelta, il nome, la **distanza** e la direzione. Per la distanza servono il locatore della stazione e il tuo (impostazioni o GPS).

I collegamenti fatti restano nella radio (`OK` tenuto, `5`). Per portarli in un logbook, collega il cavo e apri `esporta-registro.bat` su Windows (scollega prima le altre radio e scegli la porta del cavo), oppure `python3 tools/adif.py`: scrive un file **ADIF** (servono Python e `pip install pyserial`).

## App Android

**[⬇ Scarica l'app](download/vtm-digital-android.apk)** (Android 8 o successivo)

<p align="center"><img src="images/app.png" width="720" alt="L'app: lista dal vivo, registro e mappa"></p>

Via Bluetooth mostra quello che la radio decodifica in FT8 e FT4, con nazione, distanza e quello che ti manca. Dal telefono puoi **rispondere e chiamare CQ**, con un grande STOP. Tiene il registro e una mappa, salva e importa **ADIF** (anche di FT8CN) e ti avvisa quando ti chiamano. Non usa internet.

Serve il firmware di questa stessa pagina, con il Bluetooth della radio acceso (`MENU` `0` `9` `2` `1`). Imposta anche il **blocco con PIN** della radio: senza, chiunque sia vicino può collegarsi. Se il telefono si allontana, quello che ha avviato si ferma entro 8 secondi. Altro in [android](android).

## CW

In modalità HF con il modo CW, premi `V/M` o `PTT`.

<table>
<tr>
<td align="center" valign="top" width="50%"><img src="images/screen-cw-rx.png" width="240" alt="Ricezione"><br><b>Ricezione</b><br>Velocità letta e distanza dalla nota</td>
<td align="center" valign="top" width="50%"><img src="images/screen-cw-tx.png" width="240" alt="Trasmissione"><br><b>Trasmissione</b><br>Un messaggio pronto in partenza</td>
</tr>
</table>

| Tasto | Cosa fa |
|:--|:--|
| `PTT` | il tasto telegrafico; con le palette, `PTT` punti e `PTT` laterale linee |
| `1` `2` `3` `4` | CQ, chiama la stazione, rapporto, 73 |
| `5` | si sintonizza sul segnale |
| `6` | scrive il nominativo dell’altro, altrimenti l’ultimo letto dopo DE |
| `◀` / `▶` | velocità |
| `*` | tasto verticale o palette |
| `#` | potenza |
| `0` | cancella |

## RTTY

Solo ricezione. In modalità HF con USB o LSB, premi `V/M`.

<table>
<tr>
<td align="center" valign="top" width="100%"><img src="images/screen-rtty.png" width="240" alt="RTTY"><br><b>RTTY</b><br>Il testo a caratteri grandi, sopra il formato trovato</td>
</tr>
</table>

| Tasto | Cosa fa |
|:--|:--|
| manopola, `▲` / `▼` | sintonia, 10 e 100 Hz |
| `◀` / `▶` | automatico, oppure velocità e shift fissi |
| `*` | USB / LSB, se il testo non ha senso |
| `OK` | ferma il testo |
| `0` | cancella |

## Stazioni HF

In modalità HF tieni premuto `V/M`, oppure premilo e basta in AM. Emittenti e stazioni di servizio dagli orari di [EiBi](https://www.eibispace.de), stagione B26: valgono **fino al 28 marzo 2027**. L’ora deve essere giusta, altrimenti le elenca tutte.

<table>
<tr>
<td align="center" valign="top" width="100%"><img src="images/screen-stations.png" width="240" alt="In onda adesso"><br><b>In onda adesso</b><br>Frequenza in kHz, lingua, fino a che ora; in verde quella sintonizzata</td>
</tr>
</table>

| Tasto | Cosa fa |
|:--|:--|
| manopola, `▲` / `▼` | scegli |
| `OK` | la sintonizza; l’elenco resta |
| `◀` / `▶` | banda di radiodiffusione precedente e successiva |
| `*` | tutti gli orari, oppure solo chi è in onda |

L’orario dice chi dovrebbe trasmettere, non che lo sentirai.

> [!IMPORTANT]
> Trasmetti solo dove la tua licenza lo permette. In 17, 15 e 12 m le armoniche misurate della radio sono troppo forti: **metti un filtro passa-basso da 30 MHz** tra radio e antenna. A 27 MHz non ci sono misure pubblicate, e la norma europea CB ammette solo 4 nW sulla seconda armonica: usa il filtro anche lì. In 10 m è una buona precauzione.

## Installazione

| File | Testo |
|:--|:--|
| [`vtm-digital-rt950pro-xl.ffw`](download/vtm-digital-rt950pro-xl.ffw) | **grande** |
| [`vtm-digital-rt950pro.ffw`](download/vtm-digital-rt950pro.ffw) | normale |

1. Scarica [Ferrite Console](https://github.com/FerriteFW/console/releases) e collega la radio con il cavo di programmazione.
2. Lascia che Console faccia il **backup completo** e conserva quel file: serve per tornare al firmware originale.
3. In *Install › Advanced*, o *Firmware Update* se c’è già Ferrite, spunta *Allow unsigned files* e scegli il file `.ffw`.
4. Per SSB, CW, FT8 e FT4 in HF il ricevitore ha bisogno della sua **patch SSB**: Console la prende dal file del tuo firmware originale Radtel. Senza, in HF c’è solo la AM.

Solo per la **RT-950 Pro**. Le somme di controllo sono in [`SHA256SUMS`](download/SHA256SUMS).

**CHIRP:** usa [il driver di questo firmware](chirp) (*File → Carica modulo*). I driver per il firmware originale non funzionano.

## Codice sorgente

Per compilare: [DEVELOPING.md](DEVELOPING.md); `tools/mkbtf.sh tx xl` per il testo grande, `tools/mkbtf.sh tx` per quello normale. Tutte le funzioni di Ferrite sono descritte nella [loro pagina](https://github.com/FerriteFW/ferrite).

## Crediti

Questo lavoro si appoggia a quello di altri:

- [**Ferrite**](https://github.com/FerriteFW/ferrite), di **Alex Harvey** e dei suoi collaboratori: tutto il firmware di partenza (v0.9.18, commit `1e48b792`)
- **[BG7NZL](https://github.com/bg7nzl/ferrite)**: l’FT8 per la RT-950 Pro
- **Kārlis Goba**, [ft8_lib](https://github.com/kgoba/ft8_lib), e **Joe Taylor, Steve Franke, Bill Somerville** e il gruppo WSJT-X: i protocolli FT8 e FT4
- [**Dipole**](https://github.com/marianomd/dipole), di **Mariano Dupont**: il ricevitore RTTY, il catalogo delle stazioni e la cascata scorrevole
- [**EiBi**](https://www.eibispace.de), di **Eike Bierwirth**: gli orari HF
- [RAD950](https://github.com/RAD950-Mode/rad950): le misure da cui nasce l’avviso sul filtro

**Tutti i nomi, uno per uno: [CREDITS.md](CREDITS.md).**

Licenza: [PolyForm Noncommercial 1.0.0](LICENSE.md), **nessun uso commerciale**. Required Notice: Copyright 2026 Alex Harvey (https://ferritefw.dev). La cartella [`chirp`](chirp) è GPL v3 o successiva. Il codice di questa versione è stato scritto con l’aiuto di Claude (Anthropic).

73 de **IU2VTM**
