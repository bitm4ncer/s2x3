# SSX-Tricky-Plugin für ssx3-decomp — Design

Status: Entwurf, wartet auf Freigabe. Datum: 2026-11-27.
Recherche: [`docs/research/2026-11-27-ssx-tricky-plugin-research.md`](../../research/2026-11-27-ssx-tricky-plugin-research.md).

## Intent und Warum

Tricky-Kurse sollen als eigener Peak in SSX 3 spielbar sein, mit SSX-3-Ridern,
-physik und -scoring. Inhalte kommen ausschließlich per Bring-Your-Own-Disc aus
der Tricky-ISO des Nutzers; nichts aus dem Spiel wird ausgeliefert. Danach soll
der Launcher das Plugin erkennen, seinen Zustand zeigen und mit aktivem Plugin
starten — ohne manuelle Schritte.

**Der entscheidende Befund:** Das Plugin existiert bereits. `npiriou/ssx3-decomp-more`
ist seit 2026-11-23 ein vollständiges Plugin (PR #1 von
`andersfischernielsen`, +2.175 Zeilen, 974 Dateien): 11 Kurse, 19 Events, ein
Peak „Peak Tricky", Importer aus der Tricky-ISO, 38 Rust-Hooks, MIT.
Die Engine-Seite (Katalog, Peak-Menü inkl. `OV.LUI`, Save-Guards, `plugins build`)
ist in `upstream/main` gemerged. Neu zu bauen wäre die dritte Implementierung
desselben Problems.

Damit verschiebt sich die Arbeit: **nicht Converter schreiben, sondern auf
diesem Stand verifizieren, für Windows und den Launcher fertig machen.**

## Ziele

- Ein echter Rennlauf auf dieser Maschine: Peak Tricky → Event → Results.
- Alle 19 Events laden und laufen, ohne Halt, ohne Save-Verschmutzung.
- Reproduzierbarer Windows-Weg: Disc → Prepare → Plugin-Build → Start.
- Launcher: Plugin sichtbar (Name, Peaks, Events, Status), Prepare und
  Plugin-Build als geführte Aktion, Start mit dem richtigen Binary und Env.
- Das `PLUGINS`-Capability sagt die Wahrheit (nur „aktiv", wenn installiert).

## Nicht-Ziele

- Kein eigener Importer, keine Neuentwicklung der 38 Hooks.
- Kein Tricky-Handling, keine Tricky-Charaktere, kein Tricky-Soundtrack.
- Keine Medaillen/Bestzeiten für Plugin-Events (Engine-Regel).
- Kein Katalog-Auto-Download in dieser Runde (eigenes Design, s. u.).
- Keine Änderungen an Spiel-Renderer oder Engine-Code im s2x3-Repo.

## Anti-Ziele

- Ein ISO, ein `overlay/`, ein Cache-Inhalt im Git — egal in welchem Repo.
- Ein Launcher, der stillschweigend in den Engine-Checkout schreibt.
- Ein „funktioniert"-Claim ohne Rennlauf und ohne Memory-Card-Vergleich.

## Constraints

- Engine: `C:\Users\konta\Projects\ssx3\ssx3-decomp`, lokaler Branch
  `pr/menu-fill` (47 hinter `upstream/main` `70d1af9`), nicht resetten.
- Plugin: `npiriou/ssx3-decomp-more` @ `dd61933`, MIT, kein Spielinhalt.
- Discs: SSX 3 USA `SLUS-20772` (`C:\Games\SSX 3\SSX 3 (USA).iso`),
  Tricky USA `SLUS-20326` (`P:\...\SSX Tricky (USA).iso`, Serial geprüft).
- Windows, PowerShell 5.1, Python 3.10.11, Rust 1.94.
- Jeder Commit als `bitm4ncer <175125780+bitm4ncer@users.noreply.github.com>`.
- Engine-Änderungen nur als eigener Upstream-PR, nie im s2x3-Repo.

## Ansätze

1. **Aufsetzen und integrieren (gewählt).** Bestehendes Plugin als Basis,
   Windows-Verifikation, Härtung, Packaging; Launcher-Slice. Aufwand: Tage.
   Risiko: fremder Code, aber MIT und vom Engine-Maintainer mitgeschrieben.
2. **Nur nutzen, nichts forken.** Kein eigener Fork; Windows-Fixes als PRs an
   `npiriou`; Launcher trotzdem in s2x3. Weniger Kontrolle über Release und
   Pin, dafür kein zweites Repo.
3. **Neu bauen.** Converter + Hooks selbst. Verworfen: 974 Dateien, davon
   hunderte MB Konverterlogik; kein Erkenntnisgewinn.

Entscheidung: **Ansatz 1**, Fork `bitm4ncer/ssx3-tricky-plugin` (Arbeitsname),
Fixes zusätzlich als PR zurück. Der Fork pinnt den Engine-Commit und ist die
Quelle für das Install-Artefakt.

## Format-Analyse (verifiziert)

Der Importer liest die Tricky-ISO **direkt** (ISO9660 + COFB/RefPack); der
`ssxtricky`-Decomp wird nicht gebraucht.

| Tricky (Quelle) | SSX 3 (Ziel) | Werkzeug |
| --- | --- | --- |
| `DATA/MODELS/<CODE>.BIG` (COFB, RefPack) | ein `DATA/WORLDS/TR_<CODE>_<R\|F>.BIG` pro Kurs/Modus | `tricky_assets`, `ssx3_world_archive` |
| PBD-Terrain (Bezier-Patches) | Type-1 `WorldPatch`, unverändert trianguliert | `ssx3_world_build` |
| LTG-Instanzlisten | Type-3 Instances, nur Race-relevante | `tricky_assets`, `ssx3_models` |
| Prefab-Modelle, Materialien | Type-2 MDR, Type-0 Materialien | `tricky_models`, `ssx3_models` |
| SSF-Kollision | Type-12 Mesh/Sphere-Bodies | `tricky_collision`, `ssx3_collision` |
| PBD-Splines | Type-8 `WorldSpline` | `ssx3_splines` |
| AIP-Routen | Type-14 `WorldAIP` | `ssx3_aip` |
| SSH-Texturen/Lightmaps | Type-9/10 Shared Resources, TexMan-Slots | `tricky_ssh`, `ssx3_surfaces` |
| Sky, Movies, Crowds, Sounds, UI-Karten | native SSX-3-Contracts | `ssx3_tricky_sky/movies/crowds`, `tricky_audio`, `tricky_ui_assets` |
| Tricky-Physik, -Tricks, -Scoring | **nicht importiert** — Template-Event `ARA1`/`ASS1` liefert alles | — |

Belegte Größen (Garibaldi): 3.885 Terrain-Patches, 114 Materialien, 100
Texturen + 16 Lightmaps, 622 Modelle, 3.246 Instanzen, 412 Mesh- und 56
Sphere-Kollisionen, 169 Splines, 90 AI-/14 Race-Routen, 529 Property-Records.
Ein Archiv: **~117 MB**, **1.590 Textur-Slots** (> 1.500 → TexMan-Hooks nötig).

Bekannte Engstellen (aus Engine-Doku und Host-Review):

- Guest-Heap: konvertierte Welten lassen nur wenige hundert KB statt ~2 MB;
  Texturen pro Stream-Gruppe deduplizieren.
- Kollision: der 64-Eintrag-Hit-Buffer bei `0x334888` prüft die Kapazität nicht;
  Trefferzahl niedrig halten.
- Section-Tabellen: 50 logische Slots, Event-Tabelle statisch; das Plugin least
  den Slot des Template-Events und stellt ihn beim Verlassen zurück.
- Menü: max. 4 Plugin-Peaks, 10 Events pro Liste — 9 Race + 10 Freestyle passen.
- Weltname: `TR_<CODE>_<R|F>`, ≤ 15 Zeichen, keine Kollision mit Retail.

## Converter-Architektur (bestehend, übernommen)

```
plugins/tricky/
  plugin.toml          id, api, serials, [prepare], [code], 1 Peak, 19 Events
  prepare/prepare.py   Entry: liest SSX3_PLUGIN_{DISC,OUT}, SSX3_BASE_DISC
  tools/               prepare_tricky_tracks.py + 30 Konverter-Module
  src/                 ssx3-plugin-tricky: 38 Hooks, kein Menü-Code
  retained/            nie installierte Ports (nicht kompiliert)
```

Ablauf: `prepare.py` → `prepare_tricky_tracks.main()` → pro Kurs/Modus
`build_tricky_world.build()` → `rename_world()` benennt `bam.*`-Member in
`TR_*.BIG` um → Manifest-JSON mit Fingerprint → `ready`.

Ausgabe (nur Cache, nie Git):

```
$SSX3_PLUGIN_OUT/overlay/DATA/WORLDS/TR_GARI_R.BIG
$SSX3_PLUGIN_OUT/overlay/DATA/WORLDS/TRICKY/GARI-race.json   (Slots, Fingerprint)
$SSX3_PLUGIN_OUT/overlay/DATA/{AUDIO,UI}/...
$SSX3_PLUGIN_OUT/ui/tricky.png                                (256x256)
$SSX3_PLUGIN_OUT/ready
```

Windows-Cache: `%LOCALAPPDATA%\SSX3\plugins\tricky`.

Gemessen: Garibaldi Race+Freestyle in **14,6 s**, 234 MB; alle 19 Events
hochgerechnet ~2,3 GB. `SSX3_TRICKY_COURSES` und `SSX3_TRICKY_FORCE` bleiben
als Abkürzungen.

## Launcher-Integration

Es gibt bereits `docs/superpowers/specs/2026-11-26-map-packs-design.md`
(Katalog, Install, Toggle, Prepare, Launch). Dieses Design baut **nicht** einen
zweiten Maps-Bereich, sondern liefert den Tricky-Vertical-Slice davon und
korrigiert zwei Punkte.

**Rig-Panel (statt nur Caps):**

```
Rig
  Region   USA · SLUS_207.72
  Engine   …\ssx3-decomp            [ready]
  Disc     SSX 3 (USA).iso
  Saves    …
  ─────────────────────────────────────────
  Peak Tricky                  [bereit]  [Starten]
  SSX Tricky courses · 1 Peak · 19 Events
  Tricky-Disc  P:\…\SSX Tricky (USA).iso   [ändern]
  [Prepare]  [Plugins bauen]   letzte Zeile: "Importing Alaska / race"
```

**Datenfluss:**

- Neue Commands: `plugins_state()` (Liste + Status + Capability),
  `plugin_prepare(id)`, `plugins_build()`, `plugin_set_disc(id, path)`.
- Status-Quelle: `plugin.toml` lesen (Peaks/Events/`[prepare]`/`[code]`) und
  `ssx3 plugins list` mit gesetzten Env-Variablen ausführen; dessen Text im
  Detail anzeigen. `--json` ist ein Upstream-Follow-up.
- Prepare/Build laufen als Job mit Log (Muster `spawn_build`/Textur-Packs),
  nicht blockierend, mit sichtbarem letzten Log-Satz.
- Launch: `SSX3_PLUGIN_DIR`, `SSX3_DISC_DIR` setzen; wenn ein aktives Plugin
  `[code]` hat **und** `target/game/ssx3-custom.exe` existiert, dieses starten,
  sonst `ssx3.exe` mit klarer Meldung („Plugin-Code nicht gebaut").
- Capability: `plugins` wird aus dem erkannten Plugin-Ordner berechnet, nicht
  mehr statisch `true`.

**Installationsort (Korrektur):** Code-Plugins müssen unter
`<Engine>/plugins/<id>` liegen, weil ihr `Cargo.toml` `../../crates/...`
auflöst. `paths.plugins`/`SSX3_PLUGIN_DIR` allein reicht nicht. Zwei Wege:

- **Interim:** der Launcher installiert Code-Plugins nach `<Engine>/plugins`;
  das ist der von der Engine dokumentierte Ort, aber ein Schreibzugriff in den
  Checkout (dort nicht gitignored). Nur nach Bestätigung, nie still.
- **Sauber:** Upstream-Fix in `workspace.rs`: den Plugin-Ordner nach
  `target/ssx3-custom/plugins/<id>` kopieren und dort die Engine-Pfade
  absolut einsetzen. Dann funktioniert `SSX3_PLUGIN_DIR` auch für Code.

Der Fix ist klein und upstream-fähig; er gehört in Workstream B
(`docs/upstream/`) und in den Fork-Pin.

## Milestones

Die ursprüngliche Reihenfolge (M1 ein Kurs … M5 Launcher) ist teilweise
erledigt. Neue Reihenfolge:

| # | Was | Abnahme |
| --- | --- | --- |
| M0 | Freigabe dieses Docs | OK des Nutzers |
| M1 | **Windows-Baseline**: Plugin nach `<Engine>/plugins/tricky`, `plugins list`, `prepare garibaldi`, `plugins build`, `SSX3_EVENT=tricky/garibaldi` headless 7.500 Frames | kein Halt, Screenshot, Log ohne fehlende Slots; `plugins build` baut `target/game/ssx3-custom.exe` |
| M2 | **Alle 19 Events**: voller Prepare, je Event 7.500 Frames headless; `plugin_menu_test.py` grün | 19/19 ohne Halt; Peak-Liste korrekt; Memory Card unverändert (md5) |
| M3 | **Echter Menü-Lauf**: Select Peak → Peak Tricky → Race → Results → Restart → Quit; Freestyle einmal | Frames geprüft, Results korrekt, Save-Regionen unverändert |
| M4 | **Härtung + Packaging**: Fork, Engine-Pin, README/Install, ZIP (nur Code), CI-Check „kein Spielinhalt", Windows-Fallbacks | frischer Klon + ZIP installieren und M1 wiederholen |
| M5 | **Launcher-Slice**: Rig-Panel, Status, Prepare/Build-Jobs, Custom-Binary, Env, Capability | Play aus dem Launcher → Peak Tricky → Rennen; ohne manuelle Env-Arbeit |
| M6 | **Upstream**: `plugins list --json`, Code-Plugin-Pfad-Fix; Notes in `docs/upstream/` | PRs offen/merging, s2x3 baut ohne lokale Patches |

## Verifikation

- `tools/plugin_menu_test.py` (Peak-Liste, Limits, Save-Guards, `OV.LUI`).
- Headless-Läufe mit `SSX3_INPUT` + `SSX3_SHOTS`; Frames visuell prüfen.
- Memory-Card: Kopie ziehen, vor/nach Rennen `md5` vergleichen.
- RAM-Gate: Retail-Event mit und ohne Plugin (`SSX3_PLUGINS=0`) identisch.
- Launcher: `cargo test` + `cargo build` (Workspace und `src-tauri`), Play-Flow,
  Log ohne neue Fehler.
- Kein `overlay/`, `*.BIG`, `*.iso` in `git status` beider Repos.

## Offene Risiken

1. **Baut das Plugin gegen aktuelles `main`?** Es wurde gegen
   `feat/plugin-events` verifiziert; `main` ist seither weiter. M1 klärt es.
2. **Fehlende Hook-Slots**: 38 Hooks, einige Funktionen sind upstream noch
   generiert. `has_slot` loggt Lücken; dann `hookable.txt`-PR.
3. **Guest-Heap/Kollision** können einzelne Kurse zum Hängen bringen; M2
   findet es, Fix ist Importer-Deduplizierung bzw. Kollisionsfilter.
4. **`plugins build` dauert Minuten** und braucht Rust; der Launcher muss das
   als Job mit Fortschritt zeigen, nicht als hängenden Klick.
5. **Fork-Ownership**: Name und Repo müssen dem Nutzer gehören; Fixes zurück
   an `npiriou` und `andersfischernielsen`.

## Dem Builder überlassen

- Aufteilung der Launcher-Commands und DTOs, Wiederverwendung von
  `spawn_build`/Job-Status.
- Genaue Log- und Fehlertexte.
- Ob der Interim-Installort oder sofort der Upstream-Fix gebaut wird.
- Testaufteilung und die Reihenfolge der 19 Headless-Läufe.
