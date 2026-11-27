# Tricky-Plugin: Windows-Verifikation und Packaging — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Das bestehende Tricky-Plugin auf Windows mit den Discs des Nutzers nachweislich spielbar machen und als installierbares, spielinhaltfreies Paket pinnen.

**Architecture:** Kein neuer Converter. Der vorhandene Importer erzeugt pro Kurs/Modus ein SSX-3-Weltarchiv im Plugin-Cache; die 38 Hooks werden über `ssx3 plugins build` in `target/game/ssx3-custom.exe` gelinkt. Jeder Milestone endet mit einem headless Rennlauf und einem Save-Vergleich.

**Tech Stack:** Rust (Engine-Checkout), Python 3.10 (Importer), PowerShell 5.1, SSX-3- und Tricky-USA-ISO.

**Spec:** `docs/superpowers/specs/2026-11-27-tricky-plugin-design.md`

## Global Constraints

- Kein Spielinhalt (ISO, `overlay/`, `*.BIG`, Cache) in irgendeinem Git-Repo; Ziel ist immer der Cache (`%LOCALAPPDATA%\SSX3\plugins\tricky`).
- Engine-Checkout `C:\Users\konta\Projects\ssx3\ssx3-decomp` nicht resetten; lokaler Branch `pr/menu-fill` bleibt.
- Plugin-Quelle: `npiriou/ssx3-decomp-more` @ `dd61933`, MIT.
- Discs: SSX 3 `C:\Games\SSX 3\SSX 3 (USA).iso` (`SLUS-20772`), Tricky `P:\File Archive\Games\SSX Tricky\PlayStation2\SSX Tricky (USA).iso` (`SLUS-20326`).
- Jeder Commit: `git -c user.name="bitm4ncer" -c user.email="175125780+bitm4ncer@users.noreply.github.com" commit`.
- Engine-Änderungen nur als eigener Upstream-PR, nie im s2x3-Repo.

## Review Focus

- **Falsche Disc-Region:** eine PAL-Tricky-ISO muss mit lesbarer Meldung abbrechen, nicht mit einem halben Import.
- **Fehlender Hook-Slot:** wenn eine der 38 Funktionen keinen Slot hat, darf das Plugin nicht stillschweigend halb aktiv sein — Logzeile prüfen.
- **Guest-Heap/Kollision:** ein Kurs kann ohne Fehlermeldung hängen; „kein Halt" ist das Kriterium, nicht „Prozess läuft".
- **Memory Card:** ein Plugin-Rennen darf keine Records/Medaillen schreiben; md5 vor/nach.
- **Abgebrochener Prepare:** ein halb geschriebener Cache darf nicht als `ready` gelten.

---

### Task 1: Plugin im Engine-Checkout sichtbar machen

**Files:**
- Create: `<engine>\plugins\tricky` als Junction auf `C:\Users\konta\Projects\ssx3\ssx3-decomp-more`
- Keine Repo-Änderung.

**Interfaces:**
- Produces: `plugins/tricky` mit `plugin.toml`, `prepare/`, `src/`, `tools/`.

- [ ] **Step 1: Junction anlegen**

```powershell
New-Item -ItemType Directory -Force C:\Users\konta\Projects\ssx3\ssx3-decomp\plugins | Out-Null
cmd /c mklink /J C:\Users\konta\Projects\ssx3\ssx3-decomp\plugins\tricky C:\Users\konta\Projects\ssx3\ssx3-decomp-more
```

- [ ] **Step 2: Discovery prüfen**

```powershell
$env:SSX3_PLUGIN_DIR='C:\Users\konta\Projects\ssx3\ssx3-decomp\plugins'
$env:SSX3_DISC_DIR='P:\File Archive\Games\SSX Tricky\PlayStation2'
C:\Users\konta\Projects\ssx3\ssx3-decomp\target\game\ssx3.exe plugins list
```

Erwartet: eine Zeile `tricky  needs ... (Rust code, NOT in this build: ...)`; keine `invalid:`-Meldung. Wenn `invalid`, die gemeldeten Manifest-Fehler zuerst beheben.

- [ ] **Step 3: Disc-Erkennung prüfen**

Erwartet in derselben Ausgabe: `needs ...` nennt nicht mehr die Tricky-Disc, sobald `SSX3_DISC_DIR` gesetzt ist. Sonst Pfad/Serial prüfen (`SYSTEM.CNF` = `SLUS_203.26`).

---

### Task 2: Vollständiger Import (19 Events)

**Files:**
- Create: `%LOCALAPPDATA%\SSX3\plugins\tricky\overlay\...`, `...\ready`
- Keine Repo-Änderung.

**Interfaces:**
- Consumes: `plugins/tricky` aus Task 1.
- Produces: 19 `TR_*.BIG` plus `ui/tricky.png`, `ready`.

- [ ] **Step 1: Prepare starten**

```powershell
$env:SSX3_PLUGIN_DIR='C:\Users\konta\Projects\ssx3\ssx3-decomp\plugins'
$env:SSX3_DISC_DIR='P:\File Archive\Games\SSX Tricky\PlayStation2'
C:\Users\konta\Projects\ssx3\ssx3-decomp\target\game\ssx3.exe plugins prepare tricky
```

Erwartet: `plugin tricky: preparing from ...SSX Tricky (USA).iso`, danach 19 `Importing ...`-Zeilen, am Ende `plugin tricky: ready`. Dauer ~2–4 min.

- [ ] **Step 2: Ergebnis zählen**

```powershell
$c="$env:LOCALAPPDATA\SSX3\plugins\tricky"
(Get-ChildItem "$c\overlay\DATA\WORLDS\TR_*.BIG").Count   # 19
Test-Path "$c\ready"                                      # True
(Get-Item "$c\ui\tricky.png").Length                      # > 10000
```

- [ ] **Step 3: Kein Spielinhalt im Repo**

```powershell
cd C:\Users\konta\Projects\ssx3\ssx3-decomp-more; git status --porcelain
```

Erwartet: leer.

---

### Task 3: Custom-Build und erster Rennlauf (Garibaldi)

**Files:**
- Create: `target/game/ssx3-custom.exe`, `target/game/ssx3-custom-headless.exe`, `target/ssx3-custom/` (generiert)
- Keine Repo-Änderung.

**Interfaces:**
- Consumes: `ready` aus Task 2.
- Produces: lauffähiges Custom-Binary.

- [ ] **Step 1: Bauen**

```powershell
$env:SSX3_PLUGIN_DIR='C:\Users\konta\Projects\ssx3\ssx3-decomp\plugins'
C:\Users\konta\Projects\ssx3\ssx3-decomp\target\game\ssx3.exe plugins build
```

Erwartet: `building ssx3-custom with: ssx3-plugin-tricky`, dann `built ...\target\game\ssx3-custom.exe`. Dauer 5–20 min. Fehler wörtlich festhalten.

- [ ] **Step 2: Headless 7.500 Frames fahren**

```powershell
$shots="$env:TEMP\tricky-m1"; New-Item -ItemType Directory -Force $shots | Out-Null
$env:SSX3_EVENT='tricky/garibaldi'
$env:SSX3_SHOTS=$shots; $env:SSX3_SHOT_FROM='4000'
$env:SSX3_FILE_LOG="$shots\files.log"
C:\Users\konta\Projects\ssx3\ssx3-decomp\target\game\ssx3-custom-headless.exe 7500 --shot-every 500 2>&1 | Tee-Object "$shots\out.log"
```

Erwartet: kein `halted: Some(...)`, `[plugins] tricky`-Zeile, `data/worlds/TR_GARI_R.big` in `files.log`, mindestens ein PNG in `$shots`.

- [ ] **Step 3: Fehlende Hook-Slots prüfen**

```powershell
Select-String -Path "$shots\out.log" -Pattern 'no override slot|\[tricky\]|\[plugins\]'
```

Erwartet: keine `no override slot for:`-Zeile. Wenn doch: Adressen notieren; Task 8 (Upstream `hookable.txt`).

- [ ] **Step 4: Screenshot ansehen**

Das PNG bei Frame 4000–7000 öffnen (Read-Tool) und bestätigen: Tricky-Kurs sichtbar, HUD vorhanden, kein schwarzer Bildschirm.

---

### Task 4: Alle 19 Events headless

**Files:**
- Create: `$TEMP\tricky-m2\<event>\out.log`

**Interfaces:**
- Consumes: `ssx3-custom-headless.exe` aus Task 3.
- Produces: Halt-Matrix über 19 Events.

- [ ] **Step 1: Ereignisliste festlegen**

`garibaldi, garibaldi-freestyle, snowdream, snowdream-freestyle, elysium-alps, elysium-alps-freestyle, mesablanca, mesablanca-freestyle, merqury-city, merqury-city-freestyle, tokyo-megaplex, tokyo-megaplex-freestyle, aloha-ice-jam, aloha-ice-jam-freestyle, alaska, alaska-freestyle, untracked, pipedream, trick-tutorial`

- [ ] **Step 2: Schleife fahren**

```powershell
$bin='C:\Users\konta\Projects\ssx3\ssx3-decomp\target\game\ssx3-custom-headless.exe'
$root="$env:TEMP\tricky-m2"; New-Item -ItemType Directory -Force $root | Out-Null
$events=@('garibaldi','garibaldi-freestyle','snowdream','snowdream-freestyle','elysium-alps','elysium-alps-freestyle','mesablanca','mesablanca-freestyle','merqury-city','merqury-city-freestyle','tokyo-megaplex','tokyo-megaplex-freestyle','aloha-ice-jam','aloha-ice-jam-freestyle','alaska','alaska-freestyle','untracked','pipedream','trick-tutorial')
foreach($e in $events){
  $d=Join-Path $root $e; New-Item -ItemType Directory -Force $d | Out-Null
  $env:SSX3_EVENT="tricky/$e"; $env:SSX3_FILE_LOG="$d\files.log"; $env:SSX3_SHOTS=$d; $env:SSX3_SHOT_FROM='99999'
  & $bin 7500 2>&1 | Set-Content "$d\out.log"
  $halt = Select-String -Path "$d\out.log" -Pattern 'halted: Some' -Quiet
  "{0,-28} {1}" -f $e, $(if($halt){'HALT'}else{'ok'})
}
```

Erwartet: 19× `ok`.

- [ ] **Step 3: Ergebnis dokumentieren**

Tabelle in `docs/research/2026-11-27-ssx-tricky-plugin-research.md` ergänzen (Datum, Binary, 19/19).

---

### Task 5: Menü, Results und Save-Guard

**Files:**
- Create: `$TEMP\tricky-m3\*`

**Interfaces:**
- Consumes: Custom-Binary, Plugin im Cache.
- Produces: Nachweis „Menü → Peak Tricky → Rennen → Results" und unveränderte Memory Card.

- [ ] **Step 1: Menu-Run des Plugins ausführen**

```powershell
cd C:\Users\konta\Projects\ssx3\ssx3-decomp-more
python tools\menu_run.py --root C:\Users\konta\Projects\ssx3\ssx3-decomp --event garibaldi --frames 6000 --shots "$env:TEMP\tricky-m3"
```

(Argumente laut `--help` prüfen; das Skript erwartet `plugins/tricky` und das Custom-Binary.)

Erwartet: Log zeigt `[plugin-menu] peak tricky/tricky`, `start tricky/garibaldi`, Welt `TR_GARI_R.big`.

- [ ] **Step 2: Memory Card vor/nach vergleichen**

```powershell
$card="$env:LOCALAPPDATA\SSX3\ssx3-mc0.ps2"
(Get-FileHash $card -Algorithm MD5).Hash
# Rennen aus Task 3/5 laufen lassen, dann erneut hashen
```

Erwartet: identisch. Wenn nicht: `[career-guard]`-Zeilen im Log suchen; das ist ein Blocker.

- [ ] **Step 3: Results-Screen ansehen**

Screenshot bei ~35.000–40.000 Frames (Garibaldi ohne Lenkung bis Results) prüfen: Platzierung und Kursname „Garibaldi", kein Medal/Reward-Eintrag.

---

### Task 6: Fork und Packaging

**Files:**
- Create: GitHub-Repo `bitm4ncer/ssx3-tricky-plugin` (Fork von `npiriou/ssx3-decomp-more` @ `dd61933`)
- Create: `README.md`-Abschnitt „Windows", `docs/COMPAT.md` (Engine-Pin, Status-Matrix)
- Modify: `plugin.toml` nur falls Windows-Fallback nötig (`python3` → `python`)

**Interfaces:**
- Consumes: grüne Tasks 3–5.
- Produces: installierbares ZIP (nur Code) und gepinnten Commit.

- [ ] **Step 1: Fork anlegen und pinnen**

```powershell
gh repo fork npiriou/ssx3-decomp-more --clone=false --remote=false
# lokal: origin auf den Fork, upstream auf npiriou
```

`docs/COMPAT.md`: Engine-Commit `70d1af9` (oder den tatsächlich getesteten), Plugin-Commit, Datum, 19/19-Ergebnis.

- [ ] **Step 2: Windows-Fallbacks prüfen**

`python3` existiert hier, aber nicht auf jedem Windows. `plugin.toml` bekommt eine dokumentierte Alternative (`python`), oder der Launcher setzt den Pfad. Entscheidung im README festhalten.

- [ ] **Step 3: ZIP bauen und prüfen**

```powershell
git archive --format=zip -o "$env:TEMP\tricky-plugin.zip" HEAD
```

Erwartet: kein `overlay/`, kein `*.BIG`, keine ISO; Entpacken nach `<engine>/plugins/tricky` und Task 1–3 wiederholen.

---

### Task 7: Upstream-Notizen und PRs

**Files:**
- Create: `docs/upstream/2026-11-27-plugin-code-outside-engine.md`
- Create (Engine-PR): `crates/ssx3-plugin/src/workspace.rs` Kopie+Rewrite der Plugin-Pfade
- Create (Engine-PR): `plugins list --json`

- [ ] **Step 1: Note schreiben**

Symptom, Repro, Log, Hypothese, betroffener Engine-Commit; keine Engine-Dateien im s2x3-Repo.

- [ ] **Step 2: PR vorbereiten**

Minimaler Diff, Test in `workspace.rs`, Commit-Author `bitm4ncer`. PR gegen `andersfischernielsen/ssx3-decomp`, Body verweist auf die Note.

---

## Verifikation (Gesamt)

| Prüfung | Kommando | Erwartung |
| --- | --- | --- |
| Discovery | `ssx3 plugins list` | `tricky … ready, 19 events` nach Prepare |
| Import | 19 `TR_*.BIG` | 19 Dateien, ~2,3 GB |
| Build | `ssx3 plugins build` | `ssx3-custom.exe` |
| Rennen | 19× 7.500 Frames | kein Halt |
| Menü | `menu_run.py` | Peak Tricky, Start, Welt `TR_GARI_R` |
| Save | md5 Memory Card | unverändert |
| Retail | `SSX3_EVENT=ARA1` mit/ohne Plugin | RAM-Gate identisch |
| Hygiene | `git status` beide Repos | kein Spielinhalt |

## Offene Punkte

- Ob `plugins build` gegen `pr/menu-fill` alle 38 Slots findet (Task 3, Step 3).
- Ob der Menü-Run ohne Lenkung bis Results kommt (Task 5, Step 3); sonst 40.000+ Frames.
- Fork-Name endgültig (`ssx3-tricky-plugin` vs. `ssx3-tricky`).
