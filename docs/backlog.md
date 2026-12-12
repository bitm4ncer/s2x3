# Backlog

Kurz gehalten: was bewusst liegen bleibt, mit Grund und nächstem Schritt.

## Tricky

- **Skybox wirkt beim Blick nach oben noch falsch.** Der Deckel (`close_upper_sky`)
  hat jetzt eine Zentrumsfarbe, die Strahlen sind weg, aber die Dome-Kante/UVs
  sind noch nicht sauber. Nächster Schritt: Screenshot vom selben Spot nach dem
  Fix vergleichen, dann entweder Deckel durch eine Zenith-Farbe ersetzen oder
  die obere Texturreihe als kurzen Zylinder fortsetzen.
- **Keine Strecken-Thumbnails in der Event-Liste.** Die Karten liegen bereits
  als `DATA/UI/TRICKY/<CODE>.SSH` vor und erscheinen auf dem Ladebildschirm.
  Die Engine kennt aber nur ein Bild pro Peak. Nötig: `[[event]] picture` im
  Manifest, MAPGFX-Eintrag und Zeichnen im `pluginmenu`/`pluginpic`.
- **Tricky-Musik.** `tricky_audio.py` tauscht bereits Object-Sound-Bänke pro
  Kurs; Musik ist derselbe Weg über andere Bänke. Bleibt lokal (BYO-Disc).
- **Tricky-Fahrer in SSX 3.** Nur Modelle, SSX-3-Animationen: eigenes Projekt
  (Skelett-Mapping, Gewichte, Proportionen). Zwischenstufe: Textur-Skins auf
  den SSX-3-Fahrern.
- **Plugin-Download pinnt Upstream ohne die Launcher-Fixes.** Der Tab klont
  `npiriou/ssx3-decomp-more`; die Logo-/Sky-Fixes liegen derzeit nur im lokalen
  Fork-Branch `s2x3/ui-palette` und in `sdump/plugins/tricky`. Nächster Schritt:
  eigenen Fork veröffentlichen und `TRICKY_REPO`/`TRICKY_PIN` darauf zeigen.

## Texturen / HD-Upscale

- **Batch-Upscaler ist gemergt (Engine-PR #108), Launcher nutzt ihn über die
  `--batch`-Probe.** Offen: den vollständigen Dump einmal mit dem gemergten
  Tool durchlaufen und die Endzeit messen. Benchmark: 256 Texturen = 189,6 s,
  hochgerechnet ca. 1,5 h für die 6.719 passenden Texturen statt 8+ h. Danach
  den lokalen Tool-Patch in `~/Projects/ssx3/sdump/tools/upscale-textures.py`
  verwerfen und das Engine-Checkout auf `upstream/main` aktualisieren.
- **Launcher schließen während eines Texture-Jobs hinterlässt verwaiste
  Python-/Real-ESRGAN-Prozesse.** Das Ergebnis wird nie als Pack übernommen,
  `.upscale-work` bleibt liegen. Beim App-Exit den Job-Baum beenden oder den
  Job beim nächsten Start erkennen/übernehmen. (Zweimal beobachtet.)
- **Batch-Fortschritt ist chunkweise.** Die UI zeigt minutenlang
  „batch N: 256 textures“, dann einen Schub `[i/n]`-Zeilen. Fortschritt pro
  Chunk (Start/Fertig/ETA) oder kleinere Chunks mit mehr Startkosten abwägen.
- **Per-Image-Pfad bricht bei manchen Texturen ab.** 30er-Benchmark: nur 10
  Ausgaben, dann Ende; die konkrete Exception wurde nicht isoliert. Batch hat
  einen Fallback, aber die Ursache (kaputtes PNG, Modell/VRAM?) sollte
  reproduziert werden, damit der Fallback nicht dauerhaft gebraucht wird.
- **`--jobs 8` crasht** (`0xC0000005`, 888 s für 27 Ausgaben). Batch ignoriert
  `--jobs`; den Schalter im Tool klemmen oder klar dokumentieren.
- **Dump-Umfang unstimmig:** 22.348 PNGs im Dump, der Engine-Extraktor meldet
  beim Re-Read „0 written, 5.714 already there, from 7.375 archives (428 bad
  entries)“. Prüfen, ob alte/doppelte Texturen im Dump liegen und ob die 428
  bad entries echte fehlende Texturen sind.
- **HD-Pack-Merge hat keinen Fortschritt.** Nach dem Upscale kopiert
  `enable_and_merge` alle HD-Texturen nach `active/` (doppelter Plattenplatz,
  kann lange dauern), ohne Event. Status/Progress ergänzen.

## Musik / BIG Mountain Ambience

- **Report „im Rennen keine Musik" ist im HEAD `c91b43f` nicht reproduziert.**
  FE-Weg (Modus 2 -> Rennen) und In-Game-Pause-Weg starten `Peak1Amb`
  nachweislich (MPF + Loop-Bank + 75 Stream-Reads, hörbar auch mit SFX = 0).
  Offen: Peak/Event des Spielers und ob es mit dem aktuellen Build noch
  auftritt (`docs/upstream/2026-12-12-big-mountain-ambience.md`).
- **Verdacht `PkTrans`-Lücke.** `InGameInit` startet die Musik nur bei
  `mSongPlaying == 0 || tag != PkTrans`; bei unverändertem Modus 2 ist
  `SetRadioMode` ein No-Op. Läuft beim Rennstart noch `pktrans`, bleibt es
  still. Test: Freeride, Peak-Wechsel, dann Event starten.
- **Ambience-Stream öffnet im Pause-Menü erst beim Fortsetzen** (keine
  `PeakN_Strm`-Reads während der Pause). Prüfen, ob der Audio-Update-Zustand
  der Pause das so vorsieht oder ob dort ein Stream verloren geht.
- **FE-Auswahl ist keine Vorschau** (nur BE-Reward-Interface + DJ aus). Für den
  Launcher/Support dokumentieren, damit „falsche Musik im Menü" nicht als Bug
  gemeldet wird.
- **Diagnose-Traces liegen nur lokal** (`SSX3_TRACE_MUSIC`,
  `SSX3_FORCE_RADIO_MODE`, `SSX3_FORCE_FE_RADIO_MODE`) auf Branch
  `s2x3/big-mountain-ambience-traces`; vor einem Upstream-PR revertieren und
  nur den minimalen Fix auf `s2x3/<slug>` stellen.

## Engine (Upstream-Notizen vorhanden)

- `SSX3_PLUGIN_DIR` auf den Standardordner findet Plugins doppelt
  (`docs/upstream/2026-11-27-plugin-ergonomics.md`).
- `plugins prepare` ohne auffindbare SSX-3-ISO endet im Python-Traceback.
- Code-Plugins außerhalb des Engine-Checkouts sind nicht baubar (relative
  `../../crates`-Pfade); Fix in `workspace.rs` (Kopie + absolute Pfade).
- `ssx3 plugins list --json` fehlt für den Launcher.
