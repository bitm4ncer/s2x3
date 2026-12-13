# Backlog

Offene Punkte, neueste zuerst. Erledigtes abhaken oder streichen.

## Launcher: Stabilität, Session, Setup (Stand 2026-12-13)

Umgesetzt am 2026-12-13 (nicht committet, siehe Arbeitsverzeichnis):
zentraler Config-Zugriff (`Config::update`, atomar), Job-Registry mit
Abbrechen und Kill beim Beenden (`s2x3_core::proc`), Session-Zustand
(Stop, Spielzeit, Crash-Hinweis, Diagnose), Schema nach der Engine-Tabelle,
Presets, Play-Varianten, `--play`, Karten-Backups, Preflight, Build-Fortschritt,
Changelog, Previous-Build, CI- und Release-Workflow.

- [ ] **Im echten Fenster durchklicken.** Die UI ist per Headless-Chromium
      gegen den Mock geprüft (33 Interaktionen), das Backend gegen die echte
      Installation (`--play`, Statusbefehle). Nicht von Hand im Tauri-Fenster
      geklickt: Dialoge, Play-Menü, Backups, Controller-Navigation, Stop.
- [ ] **Windows ungetestet:** Prozessbaum-Kill (`taskkill /T`), der
      PowerShell-Preflight (`Get-Command`, `PSDrive.Free`) und Hardlinks im
      Merge (NTFS, gleiches Laufwerk; sonst Kopie).
- [ ] **Alte Werte in `ssx3-settings.cfg`.** Das Schema folgt jetzt der
      Engine-Tabelle (`SSX3_AA=fxaa`, `SSX3_BLOOM=modern|off`,
      `SSX3_MENU_ASPECT` statt `SSX3_ASPECT`). Alte Einträge (`SSX3_AA=1`,
      `SSX3_ASPECT=16:9`, `SSX3_TICK_HZ=60`) wertet die Engine als Default;
      die UI zeigt den Default und räumt den Schlüssel beim ersten Speichern
      im jeweiligen Tab auf. `SSX3_ASPECT` bleibt als toter Eintrag stehen.
- [ ] **Schema und Engine driften wieder auseinander, sobald die Engine eine
      Einstellung ändert.** Ein `ssx3 settings --json` upstream (wie
      `plugins list --json`) würde die Tabelle aus der Engine liefern.
- [ ] **CSP ist weiter `null`.** Eine Policy braucht einen Test im echten
      Fenster (Asset-Protokoll für Pack-Previews, IPC).
- [ ] **Launcher-Update ist nur ein Hinweis** (Tags per `git ls-remote`).
      Echter In-App-Updater braucht Signaturschlüssel und einen
      Update-Endpunkt (`tauri-plugin-updater`).
- [ ] **Single-Instance und Fensterzustand** fehlen (zwei Tauri-Plugins).
- [ ] **Stop beendet auf Linux nur den gestarteten Prozess.** Mit einem
      Wrapper, der sich nicht per `exec` ersetzt (z. B. `gamescope`), hängt es
      davon ab, dass der Wrapper sein Kind mitnimmt.
- [ ] **CI und Release-Workflow sind neu und noch nie gelaufen**
      (`.github/workflows/ci.yml`, Linux-Job in `release.yml`).
- [ ] **`main.js` ist auf rund 2.300 Zeilen gewachsen.** In ES-Module
      teilen; DTO-Typen aus Rust erzeugen, damit der Mock nicht abweicht.

## Texturen / Xbox-Buttons / HD-Upscale (Stand 2026-12-12)

Pipeline: ISO → Offline-Extraktion (`ssx3 dump-textures`, alle SSH-Sheets) →
kumulativer Runtime-Dump bei jedem Start → Scan-Patch (Face-Slots,
Shoulder-Boxen, Controller) → `active/`-Merge → `SSX3_TEX_REPLACE`.
Hintergrund: `docs/handoff/2026-11-27-textures.md`.

- [ ] **Offenen Re-Read-Fall reproduzieren.** Der Extractor endet mit Exit 0
      und den Warnungen `5714 already there` / `428 skipped entries`; der Dump
      enthält aber 22.348 PNGs. Klick-Pfad im Launcher und manuellen Lauf
      vergleichen und klären, ob die 428 Einträge echte fehlende Texturen sind
      oder alte/doppelte Dumps im Ordner liegen.
- [ ] **HD-Upscale: vollständigen Dump einmal messen.** Der Batch-Modus ist
      als Engine-PR #108 gemergt; der Launcher erkennt ihn per `--batch`-Probe
      (Commit `6a56388`). 256 Texturen = 189,6 s, hochgerechnet ca. 1,5 h für
      die 6.719 passenden Texturen statt 8+ h. Danach den lokalen Tool-Patch in
      `~/Projects/ssx3/sdump/tools/upscale-textures.py` verwerfen und das
      Engine-Checkout auf `upstream/main` aktualisieren.
- [x] **Textures-Tab-Design und Tab-Wechsel.** Disc-Status mit Anzahl/Lesedatum,
      HD-Zeile, Pack-Grid, einheitliche Icons und Größen (`2e10b3b`); das
      Tricky-Panel leckt nicht mehr in den Textures-Tab (`7b4fdb0`).
- [x] **Launcher schließen während eines Texture-Jobs hinterlässt verwaiste
      Python-/Real-ESRGAN-Prozesse.** Jobs laufen in eigener Prozessgruppe und
      werden beim App-Exit beendet (`s2x3_core::proc`); Abbrechen-Knopf in der
      UI. Unter Windows ungetestet. `.upscale-work` räumt der nächste Lauf weg.
- [ ] **Batch-Fortschritt ist chunkweise.** Die UI zeigt minutenlang
      „batch N: 256 textures“, dann einen Schub `[i/n]`-Zeilen. Fortschritt pro
      Chunk (Start/Fertig/ETA) oder kleinere Chunks gegen mehr Startkosten
      abwägen.
- [ ] **Per-Image-Pfad bricht bei manchen Texturen ab.** 30er-Benchmark: nur 10
      Ausgaben, dann Ende; die konkrete Exception wurde nicht isoliert. Batch
      hat einen Fallback, aber die Ursache (kaputtes PNG, Modell/VRAM?) sollte
      reproduziert werden. Möglicher Auslöser im Launcher behoben (2026-12-13):
      `run_tool` las stderr erst nach dem Exit, ein Tool mit viel
      stderr-Ausgabe blockierte am vollen Pipe-Puffer. Noch einmal messen.
- [ ] **`--jobs 8` crasht** (`0xC0000005`, 888 s für 27 Ausgaben). Batch
      ignoriert `--jobs`; den Schalter im Tool klemmen oder klar dokumentieren.
- [x] **HD-Pack-Merge hat keinen Fortschritt.** Der Merge legt Hardlinks an
      (Kopie nur als Fallback über Laufwerksgrenzen) und sucht per `HashSet`:
      kein doppelter Plattenplatz, praktisch sofort fertig.
- [ ] **Restliche PS2-Art in nicht gematchten Sheets.** Der Patch trifft nur
      256×256-Sheets, deren Face-Slots exakt `assets/glyphs/ps2-slot{1..4}.png`
      entsprechen. Sheets mit anderem Slot-Layout (oder ein dritter
      Controller-Clone, z. B. Ladebildschirm) fehlen. Mit
      `bytes.find`-Scans über den Dump suchen.
- [ ] **Runtime-only Atlas-Abdeckung.** Pause (`75df…`) und LUI-Screen-Art
      landen erst während einer Spielsession im Dump (Start setzt
      `SSX3_TEX_DUMP`); nach der Session patcht/merged der nächste Start.
      Akzeptabel für v1; ein LUI-Dateiformatleser würde es offline lösen.
- [ ] **`.patched`-Marker vergleicht die Dateianzahl.** Ein umbenannter Dump
      mit gleicher Anzahl regeneriert das Pack nicht
      (`texreplace::complete`). Für jetzt okay; ein Content-Hash wäre exakt.

## Tricky

- [ ] **Skybox wirkt beim Blick nach oben noch falsch.** Der Deckel
      (`close_upper_sky`) hat jetzt eine Zentrumsfarbe, die Strahlen sind weg,
      aber Dome-Kante/UVs sind noch nicht sauber. Nächster Schritt: Screenshot
      vom selben Spot nach dem Fix vergleichen, dann entweder Deckel durch eine
      Zenith-Farbe ersetzen oder die obere Texturreihe als kurzen Zylinder
      fortsetzen.
- [ ] **Keine Strecken-Thumbnails in der Event-Liste.** Die Karten liegen als
      `DATA/UI/TRICKY/<CODE>.SSH` vor und erscheinen auf dem Ladebildschirm.
      Die Engine kennt nur ein Bild pro Peak. Nötig: `[[event]] picture` im
      Manifest, MAPGFX-Eintrag und Zeichnen im `pluginmenu`/`pluginpic`.
- [ ] **Tricky-Musik.** `tricky_audio.py` tauscht bereits Object-Sound-Bänke
      pro Kurs; Musik ist derselbe Weg über andere Bänke. Bleibt lokal
      (BYO-Disc).
- [ ] **Tricky-Fahrer in SSX 3.** Nur Modelle, SSX-3-Animationen: eigenes
      Projekt (Skelett-Mapping, Gewichte, Proportionen). Zwischenstufe:
      Textur-Skins auf den SSX-3-Fahrern.
- [ ] **Plugin-Download pinnt Upstream ohne die Launcher-Fixes.** Der Tab klont
      `npiriou/ssx3-decomp-more`; die Logo-/Sky-Fixes liegen derzeit nur im
      lokalen Fork-Branch `s2x3/ui-palette` und in `sdump/plugins/tricky`.
      Nächster Schritt: eigenen Fork veröffentlichen und `TRICKY_REPO`/
      `TRICKY_PIN` darauf zeigen.

## Musik / BIG Mountain Ambience

- [ ] **Report „im Rennen keine Musik“ ist im HEAD `c91b43f` nicht
      reproduziert.** FE-Weg (Modus 2 → Rennen) und In-Game-Pause-Weg starten
      `Peak1Amb` nachweislich (MPF + Loop-Bank + 75 Stream-Reads, hörbar auch
      mit SFX = 0). Offen: Peak/Event des Spielers und ob es mit dem aktuellen
      Build noch auftritt (`docs/upstream/2026-12-12-big-mountain-ambience.md`).
- [ ] **Verdacht `PkTrans`-Lücke.** `InGameInit` startet die Musik nur bei
      `mSongPlaying == 0 || tag != PkTrans`; bei unverändertem Modus 2 ist
      `SetRadioMode` ein No-Op. Läuft beim Rennstart noch `pktrans`, bleibt es
      still. Test: Freeride, Peak-Wechsel, dann Event starten.
- [ ] **Ambience-Stream öffnet im Pause-Menü erst beim Fortsetzen** (keine
      `PeakN_Strm`-Reads während der Pause). Prüfen, ob der Audio-Update-
      Zustand der Pause das so vorsieht oder ob dort ein Stream verloren geht.
- [ ] **FE-Auswahl ist keine Vorschau** (nur BE-Reward-Interface + DJ aus).
      Für Launcher/Support dokumentieren, damit „falsche Musik im Menü“ nicht
      als Bug gemeldet wird.
- [ ] **Diagnose-Traces liegen nur lokal** (`SSX3_TRACE_MUSIC`,
      `SSX3_FORCE_RADIO_MODE`, `SSX3_FORCE_FE_RADIO_MODE`) auf Branch
      `s2x3/big-mountain-ambience-traces`; vor einem Upstream-PR revertieren
      und nur den minimalen Fix auf `s2x3/<slug>` stellen.

## Upstream-Engine (Workstream B)

- [x] **Batch-Upscaler gemergt:** PR
      <https://github.com/andersfischernielsen/ssx3-decomp/pull/108>, Branch
      `s2x3/upscale-batch`, Commit `23a3977`. Der Launcher nutzt ihn, sobald
      das Engine-Checkout den Stand hat.
- [ ] **PR für `s2x3/dump-textures`** (Offline-Extractor + `SSX3_STICK_TRICKS`
      + `pr/hud-edge`-Merge). Der Branch liegt im Engine-Checkout auf
      `s2x3/dump-textures` (Head `492c1b9` beim Handoff); nichts gepusht. Das
      gemeinsame Worktree ist inzwischen auf `s2x3/event-pictures`; vor dem
      Weiterverwenden `git log` prüfen. PR-Body-Entwurf:
      `docs/upstream/2026-11-26-dump-textures.md`. Geteilte Branches nicht
      ohne Absprache pushen.
- [ ] **428 SSH-Einträge überspringen das Dekodieren** (Mip-Chain/ungewöhnliche
      Chunk-Layouts, nur Warnungen). `file_tex` vervollständigen, wenn sie für
      die Upscale-Abdeckung wichtig werden.
- [ ] **`SSX3_PLUGIN_DIR` auf den Standardordner findet Plugins doppelt.**
      `plugin_dirs` nach dem Aufbau deduplizieren (Test mit
      `SSX3_PLUGIN_DIR == plugins/`). Quelle:
      `docs/upstream/2026-11-27-plugin-ergonomics.md`.
- [ ] **`plugins prepare` ohne auffindbare SSX-3-ISO endet im
      Python-Traceback.** Die Engine sollte vor dem Importer mit „SSX 3 image
      not found; set SSX3_ISO“ abbrechen; der Importer soll fehlende Variablen
      benennen.
- [ ] **Code-Plugins außerhalb des Engine-Checkouts sind nicht baubar**
      (relative `../../crates`-Pfade). Fix in `workspace.rs`: Plugin-Ordner nach
      `target/ssx3-custom/plugins/<id>` kopieren und Engine-Pfade absolut
      einsetzen. Bis dahin dokumentieren: Code-Plugins gehören nach
      `<Engine>/plugins/<id>`.
- [ ] **`ssx3 plugins list --json` fehlt** für den Launcher.

## Housekeeping

Stand der Engine-Branches auf `bitm4ncer/ssx3-decomp`, geprüft am 2026-12-12
gegen `andersfischernielsen/ssx3-decomp` `main` (`c930326`, PR #198):

- [x] **Gemergte Fork-Branches gelöscht** (2026-12-12): `s2x3/menu-fill`
      (PR #95), `s2x3/hud-edge` (PR #96), `s2x3/upscale-batch` (PR #108).
- [ ] **Altlasten `s2x3/menu-fill-pr` und `pr/all` ansehen und löschen**
      (keine gemeinsame Historie mit Upstream).
- [ ] **Offene Fork-Branches rebasen** (alle ca. 160 Commits hinter Upstream):
      `s2x3/dump-textures` (7 voraus), `s2x3/event-pictures` (10 voraus, baut
      auf `dump-textures` auf), `s2x3/big-mountain-ambience-traces` (1 voraus,
      nur Diagnose).
- [ ] **Fork-`main` ist 160 Commits hinter Upstream**; synchronisieren.
- [x] **Linux-Engine-Checkout aktualisiert** (2026-12-12):
      `~/Projects/ssx3/ssx3-decomp` steht auf Upstream `c930326` plus dem
      Stick-Tricks-Commit und ist neu gebaut.
- [ ] **`s2x3/stick-tricks`: Fork und lokal laufen auseinander.** Lokal liegt
      der rebased Commit `38eeafe` (Air-Gating auf `c930326`, ohne den alten
      `SSX3_ASPECT=cover`-Teil); auf `bitm4ncer/ssx3-decomp` liegt noch das
      Backup `19fa833` auf Basis `321776e`. Entscheiden: Fork per Force-Push
      ersetzen oder den Fork-Branch löschen. Vor einem PR aufräumen:
      `stick_pulse`/`PULSE` sind tot, der Kommentar beschreibt noch Pulse,
      ein geskriptetes Szenario fehlt.
- [ ] **`controller_rect_is_a_photo` wird nie aufgerufen**
      (`texreplace.rs`, einzige Build-Warnung). `patch_atlas` ersetzt das
      Controller-Rechteck deshalb auf jedem gematchten Sheet, auch auf den
      HUD-Varianten, die dort laut Kommentar eigene Art tragen. Gegen einen
      echten Dump prüfen, dann die Prüfung einhängen oder die Funktion
      löschen (auf dem Linux-Rechner liegt kein Dump).
- [x] **`cargo fmt` fehlt auf dem Linux-Rechner**: `rustfmt` ist installiert
      (2026-12-13), der Code ist formatiert. `clippy` fehlt weiterhin.
- [x] **Button-Art ist getrackt** (`8e57da8`); fehlt eine Datei, fällt der
      Launcher auf Inline-SVG zurück (`7081016`).
- [ ] **`assets/glyphs/ps2-slot{1..4}.png` sind aus dem Spiel geschnittene
      Sprites** (20×20, Commit `4e53cfc`) und kollidieren mit Hard Rule 1 in
      `AGENTS.md`. Ersatz: Hashes/Signaturen der vier Slots statt der Bilder
      einchecken; die Historie bleibt davon unberührt, bis sie bewusst
      umgeschrieben wird.

- [ ] **Engine-Worktree-Artefakte:** `.cache/diagnostics/*.log` und `plugins/`
      sind untracked; ignorieren oder aufräumen.
- [ ] **Worktree `C:\Users\konta\Projects\ssx3\upscale-batch` nach dem Merge
      entfernen** (`git worktree remove`).
- [ ] **Lokalen Tool-Patch in `sdump/tools/upscale-textures.py` zurücksetzen**,
      sobald das Engine-Checkout `upstream/main` mit PR #108 gepullt hat.

## Licensing flag (checked 2026-12-12)

Offene Entscheidung, das Repo ist bereits öffentlich:

- [ ] **Medevenx-Art im Repo.** `apps/desktop/src/assets/buttons/*.png`
      (seit `8e57da8` getrackt) und
      `apps/desktop/src-tauri/assets/glyphs/{a,b,x,y,rb,lb,rt,lt}.png`
      (`49ef733`, `441a034`) sind Ausschnitte aus „PlayStation Buttons“ von
      Medevenx. `THIRD_PARTY.md` nennt die Erlaubnis für private,
      nicht-kommerzielle Fan-Projekte; ob das die Weitergabe in einem
      öffentlichen Repo und in den Installern deckt, ist nicht bestätigt.
      Erlaubnis klären oder gleichwertige eigene Art erzeugen.
- [ ] **`ps2-slot{1..4}.png` stammen aus dem Atlas des Spiels** (siehe
      Housekeeping); unter Hard Rule 1 und 3 prüfen.
