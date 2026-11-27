# Plugin-Ergonomie: drei Stolpersteine auf Windows

Datum: 2026-11-27. Engine: `pr/menu-fill` (47 hinter `upstream/main` `70d1af9`),
`ssx3.exe` vom 2026-11-26. Plugin: `tricky` @ `dd61933`.

Alle drei Punkte traten beim ersten echten Windows-Durchlauf auf. Keiner
blockiert das Spielen, aber jeder erzeugt eine Meldung, die ein Nutzer nicht
deuten kann, oder verhindert einen vorgesehenen Installationsweg.

## 1. `SSX3_PLUGIN_DIR` auf den Standardordner findet jedes Plugin doppelt

**Symptom.** `ssx3 plugins list` listet dasselbe Plugin zweimal, einmal als
`invalid: id "tricky" is already used by ...`.

**Repro.**

```powershell
$env:SSX3_PLUGIN_DIR='C:\Users\konta\Projects\ssx3\ssx3-decomp\plugins'
target\game\ssx3.exe plugins list
```

```
tricky  invalid: id "tricky" is already used by ...\plugins\tricky  [...\plugins\tricky]
tricky  needs `ssx3 plugins prepare` ...                            [...\plugins\tricky]
```

**Ursache.** `crates/ssx3-engine/src/plugins.rs:17-26` pusht
`SSX3_PLUGIN_DIR` unbedingt und danach den Default `<data>/plugins`; sind beide
gleich, entstehen zwei `Roots`-Einträge mit demselben Ordner. `disc_dirs` wird
dedupliziert, `plugin_dirs` nicht.

**Fix.** `plugin_dirs.dedup()` nach dem Aufbau (oder Gleichheit prüfen und den
Default weglassen), plus ein Test mit `SSX3_PLUGIN_DIR == plugins/`.

**Warum das zählt.** Der Launcher setzt `SSX3_PLUGIN_DIR` immer explizit. Ohne
Fix wäre jedes Plugin im Launcher „invalid", sobald es im Standardordner liegt.

## 2. `plugins prepare` ohne auffindbare SSX-3-ISO endet in einem Traceback

**Symptom.** Der Importer startet, bricht sofort ab und die Konsole zeigt
`KeyError: 'SSX3_BASE_DISC'` plus Python-Stacktrace; der Nutzer sieht nicht,
dass die SSX-3-ISO fehlt.

**Repro.** `SSX3_DISC_DIR` nur auf den Tricky-Ordner setzen, `SSX3_ISO` nicht
setzen:

```powershell
$env:SSX3_DISC_DIR='P:\...\SSX Tricky'
target\game\ssx3.exe plugins prepare tricky
```

**Ursache.** `plugins_cli.rs:74-76` sucht die Basis-Disc über
`find_disc_by_serial(..., "SLUS-20772")`; wird sie nicht gefunden, übergibt
`prepare::prepare` kein `SSX3_BASE_DISC` (`prepare.rs:37-39`), und
`prepare/prepare.py:24` greift direkt auf `os.environ[...]` zu.

**Fix.** Zwei Ebenen: die Engine bricht mit „SSX 3 image not found in <dirs>;
set SSX3_ISO" ab, bevor der Importer startet; der Importer prüft die Variablen
und nennt die fehlende. Ein Traceback ist keine Fehlermeldung.

## 3. Code-Plugins außerhalb des Engine-Checkouts sind nicht baubar

**Symptom.** `ssx3 plugins build` mit `SSX3_PLUGIN_DIR=<Config>/plugins` (dem
im Launcher-Design vorgesehenen Ort) scheitert, weil die Pfad-Abhängigkeiten
des Plugins `../../crates/ssx3-game` von `<Config>/plugins/tricky` aus ins
Leere zeigen.

**Ursache.** `workspace.rs` generiert das Custom-Workspace mit absoluten
Pfaden für `ssx3`/`ssx3-plugin`, lässt aber die `Cargo.toml` des Plugins
unangetastet. Deren `path`-Abhängigkeiten sind relativ zum Plugin-Ordner und
funktionieren nur unter `<Engine>/plugins/<id>`.

**Fix (Vorschlag).** Beim Generieren den Plugin-Ordner nach
`target/ssx3-custom/plugins/<id>` kopieren (nur Code, `src/`, `Cargo.toml`,
`build.rs`) und dort die Engine-Pfade absolut einsetzen; `Package.dir` zeigt
auf die Kopie. Danach funktioniert `SSX3_PLUGIN_DIR` auch für Code-Plugins, und
der Launcher muss nicht in den Checkout schreiben.

**Bis dahin.** Dokumentieren: Code-Plugins gehören nach
`<Engine>/plugins/<id>`. `SSX3_PLUGIN_DIR` ist für Daten-Plugins gedacht.

## Nicht Teil dieser Note

- `generated/` war älter als `overrides.txt`; `python tools/setup.py` behebt
  das. Das ist der dokumentierte Weg, kein Bug.
- Ein Build mit 20 parallelen `rustc` lief in OOM; `CARGO_BUILD_JOBS=4` half.
  Maschinenabhängig, kein Engine-Fehler.
- `ssx3 plugins list --json` fehlt weiterhin (Launcher-Design); eigener,
  kleiner PR.
