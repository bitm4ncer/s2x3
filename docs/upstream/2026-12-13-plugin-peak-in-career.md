# Plugin-Peak im Karriere-Menü; Tricky-Logo mit falschen Farben

- Engine commit: `38eeafe5` (Checkout `~/Projects/ssx3/ssx3-decomp`, Branch
  `s2x3/stick-tricks`, ein lokaler Commit auf upstream `c930326a`)
- Tricky-Plugin: `npiriou/ssx3-decomp-more` @ `dd61933` (der Pin des Launchers)
- Gefunden: 2026-12-13, Spieler-Report mit zwei Screenshots
- Status: **PRs offen** (2026-12-13), vom Spieler im Spiel bestätigt:
  Plugin `npiriou/ssx3-decomp-more` #2, Engine
  `andersfischernielsen/ssx3-decomp` #209
- s2X3-Kontext: PS2-Engine, USA-ISO, `ssx3-custom` mit dem Tricky-Plugin,
  Start über den Launcher; keine Launcher-Einstellung beteiligt

Zwei getrennte Fehler in zwei Repositories. Sie brauchen zwei PRs.

## A. Das Peak-Bild (Tricky-Logo) hat falsche Farben

### Symptom

Auf „Select Peak" zeigt die Zeile `Peak Tricky` das Tricky-Logo in Blautönen
mit ausgefransten Konturen statt in Weiß, Blau und Orange.

### Beleg

- Die PNG, die der Importer schreibt
  (`~/.cache/ssx3/plugins/tricky/ui/tricky.png`), ist bereits falsch. Die
  Umwandlung in der Engine (`pluginpic.rs`) ist nicht beteiligt.
- `tools/tricky_ui_assets.py`, `peak_picture()`, ordnet die Palette vor dem
  Schreiben mit `_psmt8_palette` um (Indexbits 3 und 4 getauscht). Dieselbe
  Stelle in `native_shps()` ist für die SSH-Dateien richtig: dort erwartet der
  GS die getauschte Reihenfolge. Eine PNG braucht die Palette so, wie die
  Texel sie indexieren.
- Gegenprobe (Scratch-Skript, nichts ins Repo): das Logo `loa2` aus
  `DATA/TEXTURES/LOADING.SSH` einmal mit der Palette wie gelesen, einmal mit
  `_psmt8_palette` gerendert. Wie gelesen: korrektes Logo. Umgeordnet:
  genau das Bild aus dem Screenshot. Die Ladekarte `ldtrackgari.ssh` verhält
  sich gleich (wie gelesen korrekt).

### Korrektur (lokal)

Plugin-Checkout `plugins/tricky`, Branch `s2x3/peak-picture-palette`, ein
Commit: die Umwandlung ist eine eigene Funktion `card_rgba()` ohne die
Umordnung, mit Test (`tools/test_tricky_ui_assets.py`). `native_shps()` ist
unverändert. Geprüft: die 13 Tests des Plugins; die neu erzeugte PNG zeigt das
Logo in Weiß, Blau und Orange.

PR: `npiriou/ssx3-decomp-more` #2. Nach dem Merge `TRICKY_PIN` in
`apps/desktop/src-tauri/src/tricky.rs` anheben. `[local]`: Solange der Pin
auf `dd61933` steht, erzeugt ein neues „Prepare" mit einem frischen Plugin
wieder das falsche Bild; der Launcher läuft damit weiter, nur das Logo ist
falsch.

## B. `Peak Tricky` erscheint im Karriere-Menü und liegt auf „All Mountain"

### Symptom

Conquer the Mountain, M-Comm, „Transport" → „Select Peak": Die Liste zeigt
`Peak 3`, `Peak 2`, `Peak 1` und in der vierten Zeile `All Mountain` und
`Peak Tricky` übereinander. Die Zeile lässt sich nicht wählen. Auch die
Texte der Info-Tafel rechts liegen doppelt übereinander (Peak- und
Mountain-Werte zugleich).

### Ursache (belegt)

Headless nachgestellt mit dem Beispiel-Plugin `menu-test` (vier Peaks) und
einer Kopie der Karte: Conquer the Mountain, Pause, Transport. `All Mountain`
liegt auf der ersten Plugin-Zeile.

1. **`pluginmenu.rs` kannte die Karriere nicht.** Bei Flow ≥ 2 zeigt das
   Spiel seine `Mountain`-Zeile; die Plugin-Zeilen blieben trotzdem in der
   Liste. Down von `Peak 1` landete auf der Plugin-Zeile, deren Accept dort
   abgelehnt wird: Was wie „All Mountain lässt sich nicht wählen" aussah, war
   die hervorgehobene Plugin-Zeile an derselben Stelle.
2. **`Mountain` wurde nur in der Layout-Tabelle nach unten gesetzt.** Der
   Skript-Block des Screens enthält eine zweite Kopie des Layout-Records jeder
   Zeile (Klasse 0x21, y = 75 für `Mountain`). Zur Laufzeit steht `Mountain`
   bei 75, die Plugin-Zeilen (ohne solche Kopie) stehen bei ihren Werten aus
   der Tabelle. Dass das Spiel die Kopie beim Einblenden anwendet, ist der
   Schluss daraus; im Code nachverfolgt ist es nicht.
3. **Es fiel nie auf,** weil das Spiel `Mountain` im Single Event selbst
   versteckt (Flow < 2: statisch und unsichtbar) und `tools/plugin_menu_test.py`
   nur Single Event fuhr.

### Korrektur (lokal)

Engine-Checkout, Branch `s2x3/plugin-peak-career` auf upstream `c930326a`:

- `lui_patch.rs`: `Mountain` wird nicht mehr verschoben. Die Plugin-Zeilen
  stehen in der Liste nach `Mountain`, damit die vier Einträge des Spiels ihre
  Plätze behalten; gezeichnet werden sie weiter unter `Peak1`. Die neue
  Reihenfolge ist eine Vorsichtsmaßnahme, kein belegtes Muss: Ob das
  Ausblenden allein gereicht hätte, ist nicht getestet.
- `pluginmenu.rs`: Bei Flow ≥ 2 werden die Plugin-Zeilen so von der Liste
  genommen, wie das Spiel es im Front End mit `Mountain` tut (statisch,
  unsichtbar); die übrigen Hooks tun dort nichts. Eine Logzeile pro Aufruf
  des Screens.
- `tools/plugin_menu_test.py`: Szenario `career_transport`.

Geprüft: alle 14 bisherigen Szenarien des Menütests bestehen; die Unit-Tests
von `lui_patch` und `pluginmenu`; Karriere-Transport im Bild (vier Zeilen,
`All Mountain` wählbar, zeigt seine Summen, Down läuft zu `Peak 3` um);
Single Event im Bild (Down von `Peak 1` geht auf den ersten Plugin-Peak).

PR: `andersfischernielsen/ssx3-decomp` #209. Das RAM-Gate ist nicht neu
gelaufen (im PR vermerkt). Das Szenario hängt von
der Ladezeit der Karte ab und meldet, wenn es den Screen nicht erreicht.

## Bis dahin

Im Launcher den Schalter „Tricky courses" ausschalten, wenn Karriere gespielt
wird (`SSX3_PLUGINS=0`): dann läuft kein Plugin-Code und das Menü ist das des
Spiels.

## 2026-12-14: follow-up, a regression from the fix in PR #209

Symptoms (career, Transport, with the courses plugin loaded): on Select Peak
Goal a second "Race" lies over "Freestyle"; on the event lists a column of
"Backcountry" rows lies over the game's events.

Cause: the fix in #209 made `sync_panels` return early on the career's
screen (after taking the plugin peak rows off the list). The code after that
return is what hides the plugin peaks' goal and event panels, so the screen's
data showed them with their template texts.

Evidence: the same scripted run (Transport, Peak 1, Freestyle) without
plugins, with the courses plugin and with only the HUD plugin: only the run
with the courses plugin shows it. HUD and font changes are not involved.

Fix: `hide_peak_rows` also hides `PlugGoals<p>` and `Plug<p>{Race,Free}Locs`.
Local commit `dc82a9a4` on `s2x3/local-play` in the engine checkout; pushed
on 2026-12-14 as second commit `2bce2a02` of PR #209 (not merged). `[local]`

Checked: with the fix, goal screen and freestyle event list of Peak 1 are
the same with and without the courses plugin (headless); on Peak 2, where the
report came from (travel there, pause, Transport, Peak 2, Freestyle), goal
screen and freestyle list are clean with the courses plugin; the 16 unit
tests of `pluginmenu` and `lui_patch` pass. Not checked: the race and
freeride lists, Peak 3, the full menu test script.
