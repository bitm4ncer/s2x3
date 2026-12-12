# BIG Mountain Ambience: kein Stream beim Rennen

- Engine commit: `c91b43f` (Checkout `~/Projects/ssx3/ssx3-decomp`, Branch `pr/menu-fill`)
- Gefunden: 2026-11-27 (Spieler-Report), untersucht 2026-11-27/28
- Status: **nicht reproduziert** im aktuellen HEAD; zwei offene Verdachtsstellen
- s2X3-Kontext: PS2-Engine, USA-ISO, Headless-Build (`--profile game`), keine Launcher-Settings beteiligt

## Symptome

Spieler wählt im Frontend (Lodge, Screen „Music") `BIG Mountain Ambience` und
startet ein Rennen. Im Menü läuft weiter Radio BIG („andere Musik"), im Rennen
ist keine Musik zu hören („gar keine music").

Screenshot: FE-Variante des Audio-Screens (Header „Music", orange Leiste), nicht
der In-Game-Screen (Header „Audio", Headphone-Icon).

## Verhalten (verifiziert)

- Modi in `cSSXAudio+0x608c`: `RADIO 0`, `REQUESTLINE 1`, `MOUNTAIN 2`,
  `PLAYLIST 3`.
- Der FE-Screen (`cFEStateAudioOptions`, Screen `16radio`) **speichert** die Wahl
  nur im BE-Reward-Interface (pro Rider) und schaltet DJ-Speech ab. Er startet
  bewusst keine Vorschau -> das Menü spielt unverändert weiter (Radio BIG, ohne
  DJ). Das erklärt den Menü-Teil des Reports, ist aber so gebaut.
- Rennstart: `cSSXAudio_InGameInit` liest Playlist + RadioMode aus dem
  BE-Reward-Interface, ruft `SetRadioMode`/`SetRadioPlayList` und danach immer
  `PickRandomSong` + `StartLocationMusic`.
- `MOUNTAIN` in `StartLocationMusic`: Peak aus der Location
  (`GetLocationPeakBit`), `PeakNAmb.mpf` laden, Stream `PeakN_Strm.mus`
  (MUSIC2.BIG) über den Pathfinder, Loop-Bank `PeakN_Ovr0.mus` als Overlay, Tag
  `PeakNAmb`, `SetVolumeEnabled(0)` — Stream-Lautstärke macht der Pathfinder.

## Reproduktion (Headless)

Basis: `target/game/ssx3-custom-headless.exe`, `SSX3_ISO`, `SSX3_AUDIO=0`,
`SSX3_WAV`, `SSX3_FILE_LOG`, `SSX3_TRACE_MUSIC` (Trace-Instrumentierung, siehe
unten). Frame = 1/60 s.

FE -> Rennen (Rennen auf Peak 1, Modus 2 wie nach der Lodge-Auswahl):

```
2400:0008:10   Start -> Hauptmenü
3400:0040:10   Down -> Conquer The Mountain
3600:4000:10   Cross -> CTM (langer Intro-Film bis ~14000)
15200:4000:10  Select Character
16400:4000:10  Zoe
17000:4000:10  Select Peak
17600:4000:10  Peak 1
20000:4000:10  Select Mode: Race
20600:4000:10  Event
21200:4000:10 / 21800:4000:10  Event-Intro
22400:4000:10  Intro skippen -> Rennen (ab ~22800)
```

In-Game-Pause (Event `SSX3_EVENT=BRA2`) als zweiter Weg:

```
700:0008:10   Start (Pause)
850/950:0040:10  zu Audio
1050:4000:10  Audio-Screen
1400:0040:10  BIG Mountain Ambience
1550:4000:10  auswählen
1700:1000:10  Triangle zurück
1800/1900:0010:10  Up -> Return
2000:4000:10  fortsetzen
```

## Evidenz

FE -> Rennen mit Modus 2 (`SSX3_FORCE_FE_RADIO_MODE=2`, exakt der Zustand nach
der Lodge-Auswahl):

```
[music] fe_purge mode=2 fe_mode=2          <- FrontEndPurge nimmt den StopSong-Zweig
[music] set_mode old=2 new=2               <- SetRadioMode ist No-Op
[music] play_music a1=36 a3=-1 mode=2
[music] start_song name="Peak1Amb"
[music] register_song ... mus="Peak1_Strm.mus" loop0="Peak1_Ovr0.mus"
```

File-Log: `Peak1Amb.mpf` 1x, `Peak1_Ovr0.mus` 9x, `Peak1_Strm.mus` **75x**;
Rennen läuft (Screenshot `2ND/6`, 25 s), Audio durchgehend
(RMS 2-10k, Peaks bis 32767).

Kontrollen:

- Gleicher Weg mit Radio: `deepend.mus` 69 Reads, spielt.
- SFX-Volume im Pause-Options auf Minimum: Ambience bleibt hörbar
  (RMS 2-5k, Peaks bis 22k) -> kein Pathfinder-Volume-Problem in diesem Fall.
- Peak 2/Peak 3 über ein `MUSIC.INF`-Overlay (`SSX3_DATA_OVERLAY_DIR`), das
  `[Peak1Amb]` auf `Peak2Amb.mpf`/`Peak2_Strm.mus`/`Peak2_Ovr0.mus` bzw. Peak 3
  umbiegt: MPF/Loop/Stream laden und streamen -> Assets vorhanden.
- Pause-Menü-Weg: Stream öffnet erst nach dem Fortsetzen (während der Pause
  keine `Peak1_Strm`-Reads). Kein Beleg für einen Fehler, aber auffällig.

## Verdacht

1. **`PkTrans`-Lücke in `InGameInit`.** Startet die Musik nur bei
   `mSongPlaying == 0 || tag != kSONGTAG_PkTrans`. Läuft beim Rennstart noch der
   `pktrans`-Jingle (Peak-Wechsel im Freeride) und ist der Modus bereits 2, ist
   `SetRadioMode` ein No-Op -> `StartLocationMusic` wird übersprungen -> Stille.
   Im Radiomodus fängt `SetRadioMode` das ab (Tag != Peak -> Neustart), im
   Mountain-Zweig nicht.
2. **Erwartungshaltung FE.** Die Lodge-Auswahl ändert die Menümusik nicht (nur
   DJ aus) und das Ambience ist leiser/anders als Radio (Naturgeräusche,
   `SONGBIG=2`). Ohne bekannten Peak/Event des Reports ist „keine Musik" nicht
   von „leises Ambience" zu trennen.

## Vorschlag

Minimal, im Engine-Checkout, Branch `s2x3/<slug>`:

- In `InGameInit` den `PkTrans`-Early-Out nur für den Radiomodus gelten lassen
  bzw. bei `mRadioModeID == MOUNTAIN` immer `StartLocationMusic` aufrufen.
- Test: Freeride, Peak-Wechsel abwarten (Tag `pktrans`), dann Event starten —
  mit Modus 2 muss `PeakNAmb` starten. Danach Gegenprobe mit Modus 0.
- Kein Launcher-Change; das Setting kommt aus dem Spielstand.

## Notizen

- Diagnose-Instrumentierung (uncommitted, nur lokal, Branch
  `s2x3/big-mountain-ambience-traces`): `SSX3_TRACE_MUSIC`-Logs in
  `bankmanager.rs`, `bankmonitor.rs`, `audio_system.rs`, `ssxaudio.rs` plus
  `SSX3_FORCE_RADIO_MODE` / `SSX3_FORCE_FE_RADIO_MODE`. Vor einem PR revertieren.
- `SSX3_INPUT`-Format: `frame:MASK_HEX:frames`; Nicht-Hex-Tokens lassen den
  ganzen Eintrag still fallen.
