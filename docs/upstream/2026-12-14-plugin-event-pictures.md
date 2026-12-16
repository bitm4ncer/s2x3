# Plugin-Events: eigenes Bild in der Kursliste und auf dem Ladebildschirm

- Engine: Checkout `~/Projects/ssx3/ssx3-decomp`, Branch `s2x3/local-play`
  (Stick-Tricks-WIP und der Karriere-Fix aus PR #209 liegen darunter)
- Tricky-Plugin: Checkout `plugins/tricky`, Branch `s2x3/event-pictures`
  (auf `s2x3/peak-picture-palette`, dem Stand von PR #2)
- Gefunden: 2026-12-14, Spieler-Report mit zwei Screenshots
- Status: **[local]**, kein PR. Der Spieler wartet die Antwort auf sein Issue
  im Engine-Repo ab; PRs erst nach seinem Test und seiner Freigabe.
- s2X3-Kontext: `ssx3-custom` mit dem Tricky-Plugin, Start über den Launcher;
  keine Launcher-Einstellung beteiligt

## Symptom

1. Select Event auf Peak Tricky zeigt bei jedem Kurs dasselbe Bild, das
   Tricky-Logo des Peaks.
2. Der Ladebildschirm eines Tricky-Kurses zeigt das Bild des SSX-3-Events,
   dessen Regeln er nutzt (für `ARA1` „Snow Jam"), und die Kopfzeile
   „Peak 1-Garibaldi".

## Ursache

Kein Fehler, eine Lücke im Plugin-System:

- `plugin.toml` kennt ein Bild nur pro `[[peak]]`.
- Der Ladebildschirm liest sein Bild aus `DATA/UI/COURSPIC.BIG` nach der
  Location des Template-Events (`cGameLoadScreen_LoadPictures`, 0x233048:
  Namenstabelle 0x442950, Format `|%s.ssh`).
- Die Kopfzeile schreibt `cGameLoadState_SetupQPWidget` (0x2464e8) ins Widget
  „Location": `%s-%S` aus dem Peak-Namen des Templates (`kT_Peak1name`) und
  dem Kursnamen. Den Kursnamen ersetzt die Engine schon, den Peak nicht.

## Änderung in der Engine

- `[[event]] picture` und `loading_picture` in `plugin.toml`
  (`ssx3-plugin`: `manifest.rs`, `catalog.rs`), beide optional, beide auf den
  Content-Ordner beschränkt wie das Bild des Peaks. `loading_picture` fällt
  auf `picture` zurück.
- `pluginmenu.rs`: In der Kursliste (Modus 2) wird das Bild des markierten
  Events angefordert, sonst das des Peaks. Die Bilder sind Member
  `plev_<n>.ssh` der erzeugten `MAPGFX.BIG`.
- `pluginpic.rs`: `patch_courspic` erzeugt `COURSPIC.BIG` mit einem Member
  `PLG<nnn>.ssh` pro Ladebild.
- Hook auf `cGameLoadScreen_LoadPictures`: Für ein Plugin-Event mit Ladebild
  steht während des Aufrufs in allen 17 Namensfeldern der Name des Members,
  danach wieder der des Spiels.
- Hook auf `cGameLoadState_SetupQPWidget`: Das Widget „Location" bekommt
  „<Peak>-<Event>".
- `event_boot.rs`: `Loading` (Kopfzeile, Bildname) wird mit der Welt des
  Plugin-Events gesetzt und gelöscht, auch beim Start über `SSX3_EVENT`.

## Änderung im Tricky-Plugin

- `tools/tricky_ui_assets.py`, `course_pictures()`: pro Kurs zwei PNGs in den
  Cache-Ordner. `ui/<kurs>.png` ist Trickys eigenes Kursbild aus
  `SSXFE.BIG` (Logo über einer Ansicht des Kurses), `ui/<kurs>-load.png`
  dieselbe Ansicht im Rahmen der SSX-3-Kursbilder mit dem Namensschild der
  Tricky-Ladekarte (`PS2LOAD.BIG`).
- `plugin.toml` nennt beide pro Event. Trick Tutorial hat kein Bild.

## Abhängigkeit

Das Manifest lehnt unbekannte Schlüssel ab (`deny_unknown_fields`). Eine
Engine ohne die Änderung meldet das Plugin als ungültig und baut es nicht
ein. Der Plugin-Stand mit Bildern darf deshalb erst nach der Engine-Änderung
verteilt werden, und der Pin des Launchers bleibt bis dahin auf dem alten
Plugin-Stand.

## Geprüft

- `cargo test -p ssx3-plugin`: 31 bestehen.
- `cargo test -p ssx3-game --lib -- lui_patch pluginmenu pluginpic`: 25
  bestehen.
- Plugin: `tools/test_tricky_ui_assets.py`, 7 bestehen.
- Headless, nur das Kurs-Plugin: Race- und Freestyle-Liste Zeile für Zeile,
  alle zehn Kurse zeigen ihr eigenes Bild; Trick Tutorial zeigt das Logo des
  Peaks.
- `tools/plugin_menu_test.py` der Engine, vollständig: alle Prüfungen
  bestehen.
- Headless, `SSX3_EVENT=tricky/tokyo-megaplex`: Kopfzeile „Peak Tricky-Tokyo
  Megaplex", Bild von Tokyo mit Namensschild.
- Headless, über das Menü mit allen drei Plugins: Snowdream startet, der
  Ladebildschirm zeigt „Peak Tricky-Snowdream" und das Bild.

## Offen

- Schwierigkeit, Höhenunterschied und Kurslänge auf dem Ladebildschirm sind
  die des Template-Events.
- Zwei-Spieler-Rennen: `SetupMPWidget` ist nicht angefasst, und der
  Ladebildschirm zeigt dort die Fahrer, kein Kursbild.
- Ladebildschirm nur für Tokyo Megaplex und Snowdream angesehen, nicht für
  die übrigen acht Kurse und nicht für Freestyle-Events.
- Das Testskript der Engine hat kein Szenario für die neuen Schlüssel.

## Lokale Commits (nicht gepusht)

- Engine, `s2x3/local-play`: „Plugin events: a picture of their own in the
  event list and on the loading screen"
- Plugin, `s2x3/event-pictures`: `d39b996`

## Nachtrag 2026-12-14: Proportionen und Himmel (nur Plugin)

Branch `s2x3/sky-cap` im Plugin-Checkout, auf `s2x3/event-pictures`.

- **Kursbild gestaucht** (Spieler-Report): Die Box neben der Liste zeigt ihr
  Bild 1,34-mal so breit wie hoch (mit einem Gitter gemessen, 4:3 und 16:10).
  Tricky zeigt die quadratischen Texturen 7/6 so breit wie hoch. Mit 32
  Pixeln Rand waren die Logos 8 % zu schmal; 19 Pixel Rand (`5ada296`).
- **Himmel mit „Vorhängen"** (Spieler-Report): Trickys Himmel ist ein
  Zylinder bis 19 Grad über dem Horizont, oben offen. Der Deckel des
  Importers zog die oberste Texelzeile jeder Ringtextur zum Zenit, das ergab
  Streifen. Jetzt ein eigenes Mesh mit eigener 64x64-Textur aus den Farben
  des Rands (`2a0fae8`). Headless auf Elysium Alps angesehen; die übrigen
  Kurse sind neu gebaut, aber nicht angesehen.
- `npiriou/ssx3-decomp-more` #2 (Logo-Farben) ist upstream gemergt
  (`5dfbdf2`).
- Himmel-Fix als PR eingereicht: `npiriou/ssx3-decomp-more` #3 (Branch
  `s2x3/sky-cap-pr`, ein Commit auf dem Upstream-Stand, ohne die Kursbilder).
