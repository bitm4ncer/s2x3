# Phase 0 — Web-Recherche: SSX-Tricky-Kurse als Peak in `ssx3-decomp`

Stand: 2026-11-27. Methode: GitHub-API (Issues/PRs/Commits), Raw-Dateien aus Repos, Web-Suche. Jede Aussage ist markiert als **VERIFIZIERT** (Quelle selbst gelesen, Zitat/Paraphrase belegbar) oder **VERMUTUNG** (Schluss aus Indizien). Nicht erreichbare Quellen sind als solche genannt.

---

## Kurzfazit

1. **Das Vorhaben existiert bereits — seit vier Tagen.** `ssx3-decomp` hat am 2026-11-22 ein Plugin-System (PR #67) und am 2026-11-23 Plugin-Events/Peaks (PR #73) gemerged; die Design-Docs nennen Tricky als ersten echten Plugin-Fall. Ein fertiger Tricky-Plugin-Prototyp von `npiriou` (11 Kurse, 19 Events, SSX-3-Physik) liegt als Fork-Branch vor und ist headless bis zum Results-Screen verifiziert.
2. **Zweite unabhängige Implementierung existiert ebenfalls:** `brad-richardson/ssx3-120` liefert Tricky-Kurse als „Tricky Courses (Alpha)" in einem 120-Hz-SSX-3-Port für Android/iOS — inklusive dokumentierter Carrier/Donor-Architektur und Known-Issues-Liste.
3. **Die Handling-Frage ist de facto entschieden:** Beide Implementierungen fahren Tricky-Geometrie mit **SSX-3-Handling, -Tricks und -Scoring**. Wer Tricky-Handling will, spielt `OpenTricky` (fertiger Xbox-Recomp, ★188) — nicht SSX 3 mit Tricky-Kursen.
4. **Der teure Teil ist nicht die Geometrie, sondern der „Host-Vertrag":** Gates, AI-Pfade, Reset-Zonen, Kollisionsbudget, Guest-Heap, Textur-Pool, Section-/Event-Tabellen, Timer. Beide Projekte landeten unabhängig beim selben Modell: ein Retail-Event („Carrier") liefert Rules/Flow, der Tricky-Kurs liefert nur Weltdaten.
5. **Community-Nachfrage ist indirekt, nicht explizit:** In `ssx3-decomp` gibt es **null** User-Issues zu Tricky/mehr Kursen. Der belegbare Wunsch ist „SSX 3 hat nur 5 Rennstrecken" (r/SSX) — nicht „Tricky-Kurse in SSX 3". Die Arbeit wurde von Contributors getrieben, nicht von Nachfrage.

---

## 1) Projekt-Landschaft

### 1.1 `andersfischernielsen/ssx3-decomp` (Ziel-Engine)

- [GitHub: ssx3-decomp](https://github.com/andersfischernielsen/ssx3-decomp) — Repo erstellt 2026-10-15, MIT, ~49 Stars, ~701 Commits (Stand Abruf 2026-11-27). README: „Fully playable", native Rust, 5.210 von 11.844 Funktionen handgeschrieben (~90 % der Per-Frame-Arbeit eines Rennens), 60/120/144/240 Hz, keine Emulation, ISO-Hash-Check (`SLUS_207.72`). **VERIFIZIERT**
- [PR #67 „Plugins: folder plugins, hooks, file overlays, ssx3 plugins build"](https://github.com/andersfischernielsen/ssx3-decomp/pull/67) — erstellt 2026-11-22, **gemerged 2026-11-22 19:45 UTC**. Body: Plugin-System ausdrücklich für „content that is not SSX 3 (the SSX Tricky courses, later On Tour or the original SSX)"; Crate `ssx3-plugin`, `plugin.toml`, `prepare`, `ssx3 plugins build`, Overlay-Layer, `hookable.txt`. **VERIFIZIERT**
- [PR #73 „Plugin events, hookable slots for the Tricky plugin, peak plan"](https://github.com/andersfischernielsen/ssx3-decomp/pull/73) — **gemerged 2026-11-23 15:23 UTC**. Body: `SSX3_EVENT=<plugin>/<event>` lädt Plugin-Welt statt Template-Welt; RAM-Gate „identical to the baseline". Enthält den Satz „Companion PR to the Tricky fork (the fork as a plugin)". **VERIFIZIERT**
- [docs/plugins.md](https://github.com/andersfischernielsen/ssx3-decomp/blob/main/docs/plugins.md) — Autoren-Guide auf `main`. Belegte Grenzen: **max. 4 Plugin-Peaks** auf dem Select-Peak-Screen, **10 Events pro Liste**, 31 ASCII-Zeichen Namen, keine Medaillen/Bestzeiten für Plugin-Events, Career-Guard schreibt keine Resultate ins Memory-Card-Profil, kein Multiplayer/Freeride für Plugin-Events. **VERIFIZIERT**
- [docs/plans/plugins.md](https://github.com/andersfischernielsen/ssx3-decomp/blob/main/docs/plans/plugins.md) — Strategie-Doc, Stand 2026-11-22: S0–S3 done, S5 done (#73), **S4 (Port der 32 noch generierten Frontend-/Game-State-Funktionen) nicht gestartet**, S6 = „Tricky as the first real plugin, with its author", S7 = On Tour. Enthält die Format-Inventur (siehe 1.6) und die offenen Fragen (u. a. „Who owns the Tricky plugin repository?"). **VERIFIZIERT**
- Issue-/PR-Suche im Repo (GitHub Search API, 2026-11-27): Stichwort `tricky` → 4 Treffer (nur PRs #67/#73, Issue #3, Issue #65). Stichwort `plugin` → 5, `course` → 8, `on tour` → 1. **Kein einziger User-Wunsch nach Tricky-Kursen, „more courses" oder „extra content".** **VERIFIZIERT**

### 1.2 `npiriou/ssx3-decomp-more` (Tricky-Plugin-Prototyp)

- [GitHub: npiriou/ssx3-decomp-more](https://github.com/npiriou/ssx3-decomp-more) — Fork von ssx3-decomp, Default-Branch `codex/bonus-garibaldi`, letzter Push **2026-11-23 16:11 UTC**, ★4, 793 Commits, PR #1 („Make the Tricky courses a plugin of ssx3-decomp") am selben Tag gemerged. README: „Ride the SSX Tricky courses … **with SSX 3's riders, tricks and physics**". **VERIFIZIERT**
- Umfang laut README/`plugin.toml`-Beschreibung: **11 Kurse** (Garibaldi, Snowdream, Elysium Alps, Mesablanca, Merqury City Meltdown, Tokyo Megaplex, Aloha Ice Jam, Alaska, Untracked, Pipedream, Trick Tutorial), **19 Events** (9 Race + 10 Freestyle), eigener Peak „Peak Tricky" nach den drei Spiel-Peaks, Bild `ui/tricky.png`. Kein Menü-Code — die Zeilen baut die Engine aus `[[peak]]`/`[[event]]`. **VERIFIZIERT**
- [PLAN_STATUS.md](https://github.com/npiriou/ssx3-decomp-more/blob/codex/bonus-garibaldi/PLAN_STATUS.md) — der wichtigste Statusbeleg. Verifiziert (headless, gescriptete Pad-Eingabe): Import aller 19 Archive in **~2 Minuten**; alle 19 Events starten und laufen 7.500 Frames ohne Halt/Panic; Garibaldi-Race **ohne Lenkeingabe** bis Results (5., von 6, ~36.000 Frames); Restart/Quit funktionieren; Retail-RAM mit Plugin identisch zum Baseline-Lauf; **38 Hooks** installiert, 49 zuvor redundante Hooks verworfen (RAM-Vergleich). **VERIFIZIERT**
- Bekannte Lücken (ebd.): kein Lenk-Input in den Tests (Rennen „nicht gewonnen, nur ausgefahren"), Sound des Mtn-Bank-Patch nicht angehört, Movies/Crowds nicht geprüft, nach Quit fehlt „Peak Tricky" im In-Game-Select-Peak (`OV.LUI` ungepatcht), Plugin-Events schreiben keine Medaillen/Zeiten (Engine-Regel), `cargo test` des Crate allein baut nicht. **VERIFIZIERT**
- Repo-Namensverwirrung: brad-richardson kommentiert in PR #73, das Repo sei „around when this PR opened" in `ssx3-decomp-tricky-plugin` umbenannt worden (Redirects funktionieren). Die GitHub-API findet unter diesem Namen aktuell **nichts** (404), unter `npiriou/ssx3-decomp-more` schon. **VERIFIZIERT (Kommentar) / offen (aktueller Name)**

### 1.3 `ssxdecomp/ssxtricky`

- [GitHub: ssxdecomp/ssxtricky](https://github.com/ssxdecomp/ssxtricky) — „work-in-progress matching decompilation of SSX Tricky (2001)", **21 Commits**, ★13, letzter Push **2026-10-27**. README nennt nur NTSC-U (`SLUS_203.26`, SHA1 `45e9fd5f…`), splat-Setup, `ninja`, Byte-Identitäts-Check gegen `config/checksum.sha1`. **Kein Match-Prozent, kein Badge, keine Issues** sichtbar. **VERIFIZIERT (Zahlen) / VERMUTUNG (dass der Match-Stand sehr früh ist — 21 Commits, keine Statusangabe)**
- [ssxdecomp/ssx3](https://github.com/ssxdecomp/ssx3) — PS2-Decomp von SSX 3, 81 Commits, ★47, Push 2026-11-15. Relevant als **zweite Code-Quelle** (dieselbe Disc wie ssx3-decomp), nicht als Level-Tool. **VERIFIZIERT**

### 1.4 `brad-richardson/ssx3-120`

- [GitHub: ssx3-120](https://github.com/brad-richardson/ssx3-120) — „Upscaled, 120 fps, **Tricky-capable** SSX 3 with rudimentary online", Android/iOS, gebaut aus eigener Disc, ★2 (Reichweite klein, Codebasis groß). Build-Flag `--tricky-iso <Tricky.iso>`; ohne Flag „boots stock SSX 3 only". **VERIFIZIERT**
- Feature: „Tricky courses run inside SSX 3's engine, so **SSX 3 handling, tricks and scoring** apply on Tricky blocks and gems." Menüzeile „Tricky Courses (Alpha)"; pro Kurs **genau ein Modus** (Race oder Showoff), weil der Host-Event die Regeln liefert. Tricky-Musik/Announcer nur, wenn lokal `ffmpeg` + `vgmstream-cli` installiert sind, sonst SSX-3-Soundtrack. **VERIFIZIERT**
- [docs/known-issues.md](https://github.com/brad-richardson/ssx3-120/blob/main/docs/known-issues.md) — ehrliche Alpha-Liste: Tokyo Megaplex ohne Gems, Gems rotieren nicht, Elysium/Merqury „oversaturated lighting, missing building collisions, rail gaps, animated assets standing still, see-through terrain patches", Mesablanca-Brücke verschwindet bei manchen Winkeln. **VERIFIZIERT**
- [docs/facts.md](https://github.com/brad-richardson/ssx3-120/blob/main/docs/facts.md) — verifizierte Guest-Fakten, u. a. Course→Carrier-Tabelle, „World archive per event", „Tricky out-of-bounds zones redirect into the stock fall reset", Kollisions-Capacity-Clamp, Guest-Heap-Ceiling `0x1FD8000`, Frontend-`.LUI`-Format. **VERIFIZIERT**
- [Issue #3 im ssx3-decomp-Repo](https://github.com/andersfischernielsen/ssx3-decomp/issues/3) (2026-10-22) — brad-richardson bietet genau das an: 120-Hz-Modus, Mobile-Builds und „**SSX Tricky courses converted to run in SSX 3**". D. h. die Tricky-Konvertierung war ein Contributor-Angebot, kein Maintainer-Roadmap-Punkt. **VERIFIZIERT**

### 1.5 Weitere Tricky-Ports (Wettbewerb um dieselbe Zielgruppe)

GitHub-Suche `ssx tricky`, sortiert nach Stars, 2026-11-27: [OpenTricky](https://github.com/GiZcesi/OpenTricky) ★188 (Xbox-Recomp, „feature complete", Windows, Launcher, Ultrawide/HFR), [reindance/ssx-tricky-recomp](https://github.com/reindance/ssx-tricky-recomp) ★21 (Linux-first), [MatiasRiveraC/SSX-Tricky-PC](https://github.com/MatiasRiveraC/SSX-Tricky-PC) ★7, [ed-slopper/SSX-TRICKY-RUST-REWRITE](https://github.com/ed-slopper/SSX-TRICKY-RUST-REWRITE) ★6 (Bevy, WIP), [Joelrau/SSXTrickyRebuild](https://github.com/Joelrau/SSXTrickyRebuild) ★2 (UE 5.8), [xador19/SSX-Tricky-ios-port](https://github.com/xador19/SSX-Tricky-ios-port) (Push 2026-11-27). **VERIFIZIERT (Existenz/Stars) / VERMUTUNG (dass OpenTricky die Referenz für „Tricky pur" ist — Rezeption bei SteamDeckHQ positiv)**

### 1.6 Format-Landschaft (aus dem Engine-Design-Doc)

[plan/plugins.md](https://github.com/andersfischernielsen/ssx3-decomp/blob/main/docs/plans/plugins.md), „The source games (surveyed 2026-11-22, directory listings and headers only)":

| Disc | Boot | Weltdaten |
|---|---|---|
| SSX 3 (USA) | `SLUS_207.72` | eine `DATA/WORLDS/BAM.BIG` (113 MB): `bam.sdb .ssb .phm .psm` |
| SSX On Tour (USA) | `SLUS_212.78` | `BAM.BIG` (193 MB), gleiche vier Dateien + 25 `.tp`/`.sp`-Paare, `BIG4` |
| SSX Tricky (USA) | `SLUS_203.26` | ein RefPack-komprimiertes `DATA/MODELS/<course>.BIG` pro Kurs |
| SSX (2000, PAL) | `SLES_500.30` | ein `DATA/MODELS/<course>.BIG` pro Kurs mit `.aip .map .wfx .wds .wdx .wdf .wdr .mdr .ssh` |

Schlussfolgerung im Doc: **drei verschiedene Weltformate → ein Importer pro Quellspiel ist unvermeidbar**; Vertrag zwischen Importer und Engine sind SSX 3s eigene Kursdaten. On Tour sei „likeliest to convert cheaply". Movie-Container unterscheiden sich (`MPCh` vs `SCHl`). **VERIFIZIERT (gelesen) / die On-Tour-Einschätzung ist explizit als Annahme des Docs markiert**

### 1.7 Modding-Tools

- **[SSXModding-Organisation](https://github.com/SSXModding)** (API-Abruf 2026-11-27): `SSX-ElfLdr` (Mod-Loader auf PS2, 2024), `SSXTools` (Qt-GUI + Libraries, 2023), `bigfile` (EA-BIG-Reader, 2022), `makecbxs` (BAM-`.xSB` entpacken, 2026-01), `threeui` (SSX-3-UI-Dateien, 2025-12), `SSX-Patches` (2026-11-15), `Ltg-Regenerator` (**Tricky-`.ltg`-Level-Dateien neu erzeugen**, C#, 2022), `ssxog` (SSX-2000-Decomp), `SSX3LobbyServer`, `splinebruty` (Splines auf Tricky-Maps brute-forcen). **VERIFIZIERT**
- **[GlitcherOG/SSX-Collection-Multitool](https://github.com/GlitcherOG/SSX-Collection-Multitool)** — .NET-Neuimplementierung. General: SSH/SHPS-Texturen (SSX, Tricky, SSX 3, On Tour), BIG decomp/comp („New Big, BigF, Big4 And C0FB"), LOC-Editor, MPF-Modell Extraktor/Importer (Tricky/3/On Tour), MXF (Tricky), BNK-Sound. Tricky: **(WIP) Speech, Level-Project-System, Sound-Rebuilding, Auto Level Scaler**. SSX 3: Character-DB, Music-Inf, Store/Item, Sound-Pack. **VERIFIZIERT**
- **[Linkz64/bxtools](https://github.com/Linkz64/bxtools)** — Blender-Addon (≥3.6 LTS) für „SSX Tricky level editing tools for Multitool's JSON project format": Patch-Editing (Terrain), Spline-Editing (Rails), Player-/AI-Pfad-Editing. Explizite Warnung: **Control-Grid-Topologie nicht ändern** (kein Extrude/Delete/Decimate), nur Vertex-Positionen. Für Instances/Triggers/Effects verweist es auf [IceSaw (Unity)](https://github.com/IceSawTeam/Icesaw-SSX-Level-Editor-Plugin). **VERIFIZIERT**
- Weitere: [modeco80/streaming_shape_tools](https://github.com/modeco80/streaming_shape_tools) (`.SSS`-Streaming-Shapes), [Erickson400/TheTrickyModels](https://github.com/Erickson400/TheTrickyModels) (MXF/MPF-Struktur), [SsxMapper/SSXandTrickyMapExtractor](https://github.com/SsxMapper/SSXandTrickyMapExtractor), `npiriou/mountainizer` (read-only SSX-3-Weltinspektor, 2026-07). **VERIFIZIERT**

---

## 2) Community-Stimmen

> Einschränkung: Reddit liefert für Nicht-Browser-Clients **HTTP 403** (`/comments/*.json` und `old.reddit.com` getestet am 2026-11-27). Zitate stammen aus den von der Websuche gerenderten Thread-Inhalten; Volltexte und Kommentarzahlen konnte ich nicht verifizieren. PCSX2-Forum, GBAtemp, ResetEra und YouTube-Kommentare waren über die Suche nicht auffindbar — dazu unten „nicht gefunden".

### 2.1 Wunsch nach mehr Strecken (der belastbarste Nachfrage-Beleg)

- [Replaying SSX 3 in 2024, r/SSX, 2024-10-26](https://www.reddit.com/r/SSX/comments/1gckx50/replaying_ssx_3_in_2024/) — Top-Kommentar (sinngemäß): „I wish ssx 3 had more tracks, there's only 5 to race on"; Antwort: „utterly confused why they didn't make races/slopestyle events available on every long course. **Tricky did a much better job with this.**" Ein weiterer Kommentar: „there's just not very much content in the game. Tricky is better here". **VERIFIZIERT (gerendert gelesen)**
- Ebd., Wunschliste eines Nutzers: „multiple additional peaks, **all characters from tricky as playable**, more cosmetic customizations, bigger variety of uber tricks". **VERIFIZIERT**
- Konsequenz: Die Nachfrage ist „mehr Content/Strecken", **nicht** „Tricky-Kurse mit Tricky-Physik". Charaktere werden spontan mitgenannt — das ist Scope-Erweiterung, die das Plugin bewusst nicht liefert.

### 2.2 Handling-Erwartung: gespalten, aber mehrheitlich pro SSX 3

- [Let's settle this… SSX 3 or SSX Tricky? r/ps2, 2024-01-09](https://www.reddit.com/r/ps2/comments/1924mda/lets_settle_this_ssx_3_or_ssx_tricky) — „SSX 3 is the far superior game technically, **the mechanics and gameplay are much better**"; „SSX 3: for the map, SSX Tricky: for everything else"; „SSX 3 was ambitious … however I love the **arcade style** of Tricky, the points requirement and skill". **VERIFIZIERT (gerendert)**
- [Opinions on SSX Tricky vs SSX 3, r/SSX](https://www.reddit.com/r/SSX/comments/5h54pd/opinions_on_ssx_tricky_vs_ssx_3_which_game_is) — „Tricky … a lot faster, more arcadey"; „Tricky can feel **stiffer** sometimes, very loose". **VERIFIZIERT (Snippet)**
- [SSX Tricky vs SSX3. The pros and cons, r/SSX](https://www.reddit.com/r/SSX/comments/1d6sv6a/ssx_tricky_vs_ssx3_the_pros_and_cons) — Zusammenfassung: Tricky = Arcade + Charaktere, SSX 3 = immersiv + offene Welt. **VERIFIZIERT (Snippet)**
- **Vermutung:** Ein Tricky-Kurs mit SSX-3-Handling wird von SSX-3-Spielern als „richtig" und von Tricky-Puristen als „falsch" bewertet; die Kritik wird sich an Kursschwierigkeit/Timer/Gate-Layout entzünden, nicht an der Board-Physik. Belegt ist nur die Existenz beider Lager, nicht die Reaktion auf genau dieses Feature.

### 2.3 Reaktionen auf die Ports

- [r/decomps: „SSX 3 decomp/port (Github)"](https://www.reddit.com/r/decomps/comments/1x8ls70/ssx_3_decompport_github) — „someone is finally tackling doing a decomp/port of SSX 3". **VERIFIZIERT (Titel/Teaser)**
- [r/decomps: „SSX Tricky PC Ported – OpenTricky Is Insane"](https://www.reddit.com/r/decomps/comments/1x7jvdj/ssx_tricky_pc_ported_opentricky_is_insane) — Kommentar: „I never played Tricky, but **a PC Port of SSX3 or On Tour would be great**." **VERIFIZIERT (Snippet)**
- [SteamDeckHQ, 2026-11-19](https://steamdeckhq.com/news/ssx-tricky-pc-port-like-dream-on-steam-deck) — positive Rezeption von OpenTricky auf dem Deck; der Artikel spekuliert öffentlich über KI-Einsatz anhand der `Contributors.md`-Formulierung. Zeigt: die Berichterstattung adressiert **Tricky als eigenes Spiel**, nicht als Kurs-Pack für SSX 3. **VERIFIZIERT**
- `ssx3-120` hat **0 Issues/PRs** (GitHub API, 2026-11-27) und ★2 — trotz großem Funktionsumfang praktisch keine öffentliche Feedback-Schleife. **VERIFIZIERT**
- Der Tricky-Plugin-Prototyp hat ★4 und keinen öffentlichen Release; Feedback existiert nur als Review-Kommentar von brad-richardson in PR #73 (siehe 3.4). **VERIFIZIERT**

### 2.4 Was konkret kritisiert wird (aus den Alpha-Listen, nicht aus Nutzerforen)

Die einzigen belastbaren „das fühlt sich falsch an"-Aussagen kommen von den Entwicklern selbst: fehlende Gebäudekollisionen (Durchfallen), grobe Hüllen als unsichtbare Wände, Rail-Lücken, Terrain-Löcher, AI läuft „always fast" weil Donor-AI-Events fehlen, Weltmaßstab 0,55 vs. SSX-3-Physik ungemessen, Elysium-Fahrer verschwinden nach ~20 s. **VERIFIZIERT** (siehe 3.1/3.2). Nutzerberichte zu genau diesen Punkten habe ich nicht gefunden.

---

## 3) Technik-Vergleiche: Cross-Game-Level-Ports

### 3.1 Das Referenzmodell: Carrier + Donor (SSX 3 ← Tricky)

[ssx3-120 docs/research/tricky-host-review.md](https://github.com/brad-richardson/ssx3-120/blob/main/docs/research/tricky-host-review.md), datiert **2026-10-22**, „point-in-time analysis":

- Jeder Tricky-Kurs wird in ein **Retail-SSX-3-Event („carrier")** gebacken; der Carrier liefert Gates, AI-Pfade, Reset-Pfade, Timer, Physik. Der Donor (Tricky-Disc) füllt Geommetrie, Texturen, Splines, Kollision, AI-Pfade, OOB-Zonen.
- Kurs→Carrier-Tabelle (10 Kurse): Garibaldi→ev0 Snow Jam, Snowdream→ev1 Metro-City, Elysium→ev16 The Throne (Backcountry!), Mesablanca→ev2 Ruthless Ridge, Merqury→ev4 Gravitude, Aloha→ev14 Happiness (Backcountry), Pipedream→ev11 The Junction (Pipe, Showoff), Untracked→ev7 Kick Doubt (Slopestyle), Tokyo→ev15 Ruthless (Backcountry), Alaska→ev6 Style Mile (Slopestyle). **Grund für die krummen Zuordnungen: alle brauchbaren 6-Gate-Race-Hosts waren belegt.** **VERIFIZIERT**
- Systematische Lücken pro Subsystem (Tabelle im Doc): Gates (Backcountry-Hosts werfen 2–3 von 6 Startspuren weg), AI-Pfade („Truncation on small-slot carriers (Elysium keeps 42/182, Merqury 68/145)", **alle Donor-Path-Events gestrippt** → AI ohne Sprung-/Trick-Cues), Reset/OOB (Donor-`ResetZone`-Dreiecke + Surface-Patches), Start-Records (6 Fahrer auf 2-Gate-Hosts fallen auf `starts[0]` zurück), Timer/Rules (**Showoff auf Race-Carrier endet bei „GO"; Slopestyle-Countdown ~1:20 vor langen Kursen**), Kollision (gefilterte Donor-Meshes: „skipped colliders (clip-through) vs coarse hulls (invisible walls)"), Heap. **VERIFIZIERT**
- Symptom→Mechanik, explizit als „verified reads": Elysium-Fahrer verschwinden (6 Fahrer, 2 Gates, geteilter Start-Record, AI-Netz zu dünn), Aloha-Reset springt zum Kursstart statt zur Fallstelle, „AI always fast" (Donor-Pfade ohne Events → Speed-Cap-Scan feuert nie, plus „groomed snow and 0.55 world scale"), Merqury unsichtbare Wände + Clipping + fehlendes OOB. **VERIFIZIERT**
- Die Analyse endet mit **verworfenen Optionen** (nicht entschieden): A) pro Kurs auf heutigen Carriern nachbessern, B) Re-Hosting nach Typ, C) zwei Carrier pro Kurs (Race+Showoff, verdoppelt Buildzeit/Speicher), D) Convert-Time-Fit-Gate als **Fehlerfrüherkennung statt Fix**. Und: „a Tricky-owned event/location that stops inheriting a stock host (largest unknown, not costed)" sowie „World scale 0.55 appears in no option". **VERIFIZIERT**

### 3.2 Der Plugin-Weg (ohne Carrier-Bastelei)

[npiriou PLAN_STATUS.md](https://github.com/npiriou/ssx3-decomp-more/blob/codex/bonus-garibaldi/PLAN_STATUS.md) + [engine docs/plugins.md](https://github.com/andersfischernielsen/ssx3-decomp/blob/main/docs/plugins.md):

- Statt `BAM.BIG` zu kopieren und Kurse anzuhängen, bekommt **jedes Event seine eigene Weltdatei** (`data/worlds/<id>.big`), die das Overlay vor der Disc bedient. Begründung im Engine-Doc: der Fork-Ansatz „does not compose (the retail SDB keeps next-free texture and lightmap IDs, 788 and 623)". **VERIFIZIERT**
- Was eine fremde Welt minimum braucht (aus Code gelesen, laut Doc „not yet run"): **Textur-Pool** (TexMan 2.000 Slots, 1.500 „bound" — Welten >1.500 Texturen brauchen ein Boot-Setting), **Section-/Event-Tabellen** (SectionMan matcht Namen aus dem Event gegen die SDB; Event-Tabelle ist statisch im Executable → pro Event patchen und zurück), **Sky/Shared-Slots** müssen toleriert werden. **VERIFIZIERT (als Code-Lesen markiert)**
- Harte Engine-Grenzen für das Menü: 4 Peaks, 10 Events/Liste, keine Medaillen, kein Karriere-Eintrag. **VERIFIZIERT**

### 3.3 Der Vergleichsfall mit dem größten Reifegrad: THPS

- [THPSPro (Nexus, v10.2, 2026-07-22)](https://www.nexusmods.com/tonyhawksproskater1and2/mods/121) — bringt Level aus THPS3/4, THUG1/2, THP8 und THAW in das UE4-Remake; „All levels got **level options** to setup time of day and few goals"; Known Issues u. a. „Classic Mode sound is broken", „FRC resets/ignores audio level settings". Muster: **Levelgeometrie + Minimalkonfiguration, Ziele/Regeln nur teilweise**. **VERIFIZIERT**
- [THUG Pro (Fandom, Stand 2026-11-19)](https://tonyhawkgames.fandom.com/wiki/THUG_Pro) — Custom-Content-Support seit 2018: `User/data/pre/*.prx` + `.level.json` + `.sound.json`, d. h. ein **eigenes Level-Format plus JSON-Manifest** für ein 2004er-Spiel. **VERIFIZIERT**
- Lehre für SSX: Der Markt akzeptiert „Kurs + ein paar Optionen", nicht „Kurs inkl. Original-Karrieremodus". Genau das ist die SSX-3-Plugin-Entscheidung (Template-Event liefert Rules).

### 3.4 Konkrete Portierungs-Fallstricke (belegt)

- **Kollision/Normalen/Skalierung** — [rush2recompiled docs/custom_tracks.md](https://github.com/bryantmh/rush2recompiled/blob/master/docs/custom_tracks.md): Kollisionsmeshes werden **nach Objektnamen** klassifiziert (`COL_ROAD_*`, `COL_WALL_*`, `COL_KILL_*`), nie nach Textur; „a drivable face that points down is a ceiling", Wände brauchen **eine** Fläche zur Strecke (beidseitig → Auto wird durch die Wand gedrückt); Modellierung in Metern, Engine konvertiert; flache Polygone erzeugen Kanten, die das Auto als Bodenwellen spürt → dafür „Spline Road" mit 33-Zahlen-Segmentrekorden; jede Konvertierung schreibt einen **Report**. „Not supported yet" existiert als eigener Abschnitt. **VERIFIZIERT**
- **Was man weglässt** — [librecorsa: Porting a circuit from an F1 25 mod](https://docs.librecorsa.org/porting/f1-mods/): übernommen werden AI-Spline, Meshes (nach Material-Präfix), Texturen (nur Diffuse, BC1/3/5/7), Surface-Zuordnung **nach Texturname**; **bewusst nicht** übernommen: Kameras und die eigene Physik. **VERIFIZIERT**
- **Material-/Entity-Mismatch ist unlösbar, nicht schwierig** — [Cafu „Importing Maps from other Games"](http://docs.cafu.de/mapping/cawe/porting): „converting the used textures and other material details is generally not feasible"; Materialien werden durch gültige, aber anders benannte ersetzt, Nachtexturieren ist Handarbeit. **VERIFIZIERT**
- **Asset-Referenzen umbiegen** — [UDK „Porting a Level"](https://docs.unrealengine.com/udk/Three/PortingALevel.html): pro Asset duplizieren, Referenzen ersetzen, iterativ prüfen — der generische „zwei Engines, ein Level"-Workflow. **VERIFIZIERT**
- **Engine-Limits als Designzwang** — [CTR Custom Track Tutorial](https://ctrcustomtracks.com/tutorial): nur Quad-/Triblocks, Blocklänge ≤ 60.0, BSP muss aufgehen; sonst kompiliert der Track nicht. **VERIFIZIERT**
- **Review-Erkenntnisse aus dem eigenen Ökosystem** — Kommentar brad-richardson in [PR #73](https://github.com/andersfischernielsen/ssx3-decomp/pull/73) (2026-11-23): (a) Career-Guard war nicht wasserdicht, es brauchte Hooks auf `BEScoreInt_SubmitRaceResult` (0x154ab8), `BEScoreInt_SubmitPlacement` (0x154ee8), `GameModeMan_OnRiderFinished` (0x238358) plus Finish-/Results-States und Sorgfalt bei „Next Event"; (b) konvertierte Welten lassen den **Guest-Heap auf wenige hundert KB** schrumpfen (Snow Jam: ~2 MB) → Hang im Screen-Data-Lookup ohne Fehlermeldung, Fix war Textur-Deduplizierung pro Stream-Gruppe; (c) **dichte Kollision überläuft den 64-Eintrag-Hit-Buffer** bei `0x334888` (Append ohne Kapazitätsprüfung, Ursprung `0x104e70`) → überschriebene Saved-Registers, Sprung auf 0. **VERIFIZIERT**
- **Strategie-Taxonomie** (aus den Quellen abgeleitet, **VERMUTUNG**): (1) Quellspiel nativ portieren (OpenTricky, recomp) — volle Originaltreue, kein Cross-Game-Problem; (2) Assets ins Ziel-Engine-Format konvertieren + Host-Vertrag bedienen (THPSPro, ssx3-120, npiriou-Plugin); (3) Level in einer neuen Engine nachbauen (Joelrau/UE5, ed-slopper/Bevy) — volle Kontrolle, kein Original-Feel; (4) Runtime-Interpreter für Fremdformate — **kein belegtes Beispiel gefunden**, faktisch übernimmt das ein Emulator.

---

## Konsequenzen für Design & Scope

**Die wichtigste Konsequenz: nicht neu bauen, sondern aufsetzen.** Alles, was als „MVP" definierbar ist, existiert bereits als Branch/Fork. Ein eigener Importer wäre die dritte Implementierung desselben Problems.

**MVP (eng, belegbar):**
1. **Ein Kurs, ein Modus, ein Event:** Garibaldi als Race auf einem 6-Gate-Race-Carrier. Das ist der einzige Kurs, der in beiden Referenzprojekten bis zum Results-Screen durchgetestet ist.
2. **Data-only Plugin** nach `docs/plugins.md`: `plugin.toml` + `prepare/` + Overlay, **kein** Rust-Code, **kein** Menü-Code. Peak-Zeile und Event-Liste baut die Engine.
3. **SSX-3-Handling, -Tricks, -Scoring** — nicht verhandelbar, wenn man auf dem Plugin-System bleibt (Template-Event liefert die Regeln).
4. **Kein Karriere-Eintrag:** Career-Guard an lassen; eigene Bestzeiten in einer Plugin-Datei, nicht auf der Memory Card.
5. **Harte Grenzen respektieren:** ≤4 Peaks, ≤10 Events pro Liste, 31 ASCII-Zeichen, keine Medaillen. Also: **Peak „Tricky" mit 9 Race-Events** (passt), nicht 11 Kurse × 2 Modi (=22, passt nicht).
6. **Fit-Gate im Importer** (Option D aus dem Host-Review): Gate-Anzahl vs. Fahrerzahl, behaltene AI-Pfad-Quote, platzierte OOB-Patches, Heap-Headroom, Kollisionsdichte — abbbrechen mit lesbarer Meldung statt schwarzem Ladebildschirm.

**Bewusst NICHT im MVP:**
- **Tricky-Handling/Physik** — würde den Tricky-Engine-Port bedeuten; dafür gibt es OpenTricky.
- **Tricky-Soundtrack/Announcer** — belegt nur mit lokalem `ffmpeg`+`vgmstream`, und die Rechtefrage ist ungeklärt; SSX-3-Musik ist der Default.
- **Tricky-Charaktere/Rider** — Modelle, Roster, Animationssätze; wurde von Nutzern gewünscht, ist aber ein eigenes Teilprojekt.
- **Beide Modi pro Kurs** (Race+Showoff) — verdoppelt Buildzeit, Speicher und Heap-Druck; im Host-Review explizit als Option C verworfen.
- **`BAM.BIG` mergen/umbenennen** — komponiert nicht (SDB-IDs), laut Engine-Doc nur Fallback.
- **Karriere-/Medaillen-Integration, Multiplayer, Freeride, „More"-Paging.**
- **Eigener Renderer/Shader-Anpassungen** — die Fork-Änderungen an `ssx3-gfx`/`ssx3-ps2` sind laut PLAN_STATUS nicht als generische Hooks übertragbar.

**Positionierung (Vermutung, aber naheliegend):** Der Nutzen gegenüber OpenTricky ist nicht „Tricky spielen", sondern **Tricky-Kurse im SSX-3-Fortschritt/Berg-Kontext mit SSX-3-Physik**. Genau das sollte die Kommunikation sagen — sonst ist die Reaktion „dann spiel ich doch OpenTricky".

---

## Offene Fragen / nicht gefunden

1. **Explizite Nutzer-Nachfrage nach Tricky-Kursen in SSX 3: nicht gefunden.** Kein Issue in `ssx3-decomp`, kein Reddit-Thread. Belegt ist nur „SSX 3 hat zu wenig Strecken". Wer das Feature will, sind bisher Contributoren (brad-richardson, npiriou).
2. **Aktueller Name/Ownership des Plugin-Repos unklar:** PR #73 nennt eine Umbenennung zu `ssx3-decomp-tricky-plugin`, die API liefert dort 404; `npiriou/ssx3-decomp-more` (Branch `codex/bonus-garibaldi`) ist erreichbar. Das Engine-Doc führt „Who owns the Tricky plugin repository?" selbst als offene Frage.
3. **Ist das Plugin gegen aktuelles `main` baubar?** README verlangt `feat/plugin-events`; der Branch ist seit 2026-11-23 in `main` gemerged. Ob der Fork danach rebased wurde, ist nicht belegt.
4. **S4 (32 Frontend-/Game-State-Ports) ist nicht gestartet** — unklar, welche Plugin-Funktionen ohne S4 nur über Roh-Hooks laufen und wie fragil das ist.
5. **Weltmaßstab 0,55** (Tricky-Welt vs. SSX-3-Physik) ist in beiden Projekten ungemessen; niemand hat Fahrergröße/Geschwindigkeitsgefühl quantifiziert.
6. **Kein Beleg zur Audio-Rechtslage** beim Extrahieren von Tricky-Musik per `ffmpeg`/`vgmstream` aus der Nutzer-Disc; beide Projekte machen es, keines bewertet es.
7. **Reddit-Volltexte, PCSX2-Forum, GBAtemp, ResetEra, YouTube-Kommentare: nicht erreichbar/nicht auffindbar** (Reddit 403 für Nicht-Browser; Forensuche lieferte keine SSX-3-Decomp-Threads). Community-Aussagen stützen sich auf Such-Snippets.
8. **Keine Messung, wie viele Nutzer Tricky-Kurse tatsächlich spielen** — es gibt keine Telemetrie, keine Release-Notes-Zahlen, keine Umfrage.
9. **Kein belegtes Beispiel für „Runtime-Interpreter fremder Levelformate"** in Rennspielen; alle gefundenen Lösungen konvertieren vorab.
10. **`ssxdecomp/ssxtricky` Match-Fortschritt: nicht ermittelbar** (kein Badge, keine Statusdatei im README); 21 Commits seit ~2025 deuten auf sehr frühen Stand — Vermutung.

---

## 4) Lokale Verifikation (2026-11-27, Windows)

**Discs.**
- Tricky: `P:\File Archive\Games\SSX Tricky\PlayStation2\SSX Tricky (USA).iso`, 2,7 GB.
  `SYSTEM.CNF` mit `tools/tricky_assets.read_iso_file` gelesen:
  `BOOT2=cdrom0:\SLUS_203.26;1`, `VER=1.00`, `VMODE=NTSC`. **VERIFIZIERT**
- SSX 3: `C:\Games\SSX 3\SSX 3 (USA).iso`, 2,8 GB. **VERIFIZIERT (Datei vorhanden)**

**Importer-Smoke-Test (Windows, Python 3.10.11).**
- `prepare/prepare.py` mit `SSX3_TRICKY_COURSES=garibaldi`, Zielordner im Temp:
  **14,6 s**, zwei Archive (`TR_GARI_R.BIG` 116,7 MB, `TR_GARI_F.BIG` 117,1 MB),
  `1590 texture slots`, Original-Tricky-Sky, 11 Object-Sound-Bänke,
  10 UI-Karten, `ui/tricky.png` (256x256, 13.127 Bytes), `ready`-Marker.
- Ergebnis: Der vorhandene Importer läuft auf Windows unverändert; `python3`
  wird hier über den Store-Alias auf Python 3.10 aufgelöst. **VERIFIZIERT**
- Konsequenz: 1.590 Textur-Slots liegen über der Engine-Grenze von 1.500,
  deshalb sind die TexMan-Hooks des Plugins nicht optional.
- Offen: kompletter Lauf aller 19 Events (~2,3 GB), Engine-Build mit Plugin,
  echter Rennlauf. **NICHT VERIFIZIERT**

**Checkout-Stand.**
- Engine: `C:\Users\konta\Projects\ssx3\ssx3-decomp`, Branch `pr/menu-fill`,
  47 Commits hinter `upstream/main` (`70d1af925816f12cf299fc8efdf43db55da654b0`),
  `target/game/ssx3.exe` gebaut am 2026-11-26. Die Plugin-APIs
  (`add_event_listener`, `add_read_patch`, `set_opaque_blend_hook`,
  `overlays()`, `pluginmenu` inkl. `OV.LUI`) sind im Arbeitsbaum vorhanden.
  `ssx3 plugins list` meldet „no plugins". **VERIFIZIERT**
- Plugin: `npiriou/ssx3-decomp-more`, HEAD
  `dd61933e414d5ff22b6f1e6f8926a08dd1c272f1`, MIT, kein `plugins/`-Ordner
  (das Repo *ist* das Plugin). **VERIFIZIERT**

## 5) Launcher-Bestandsaufnahme (Code gelesen, 2026-11-27)

- `Ps2Rust::binary()` (`crates/s2x3-engines/src/ps2.rs:215-223`) startet
  `target/game/ssx3.exe`, sonst `dist/ssx3.exe`.
- `launch()` (`apps/desktop/src-tauri/src/lib.rs:573-621`) reicht an
  `ps2.rs:479-512` weiter: `SSX3_ISO`, `SSX3_MEMCARD`, `SSX3_SETTINGS`,
  `SSX3_TEX_REPLACE`, `SSX3_TEX_DUMP`, alle Settings-Keys, Overrides,
  `extra_env`.
- `capabilities()` (`ps2.rs:243-256`) setzt `plugins: true` **statisch**.
  Gerendert wird das in `apps/desktop/src/main.js:399-407`; „aktiv" gibt es
  heute nicht.
- Rig ist statisches HTML (`apps/desktop/src/index.html:106-174`); JS füllt
  nur Engine/Disc/Saves und die Caps. Kein Plugin-Code im Repo (grep).
- Es existiert bereits ein Entwurf für das Gesamtfeature:
  `docs/superpowers/specs/2026-11-26-map-packs-design.md` (Katalog, Install,
  Toggle, Prepare, Launch, Status). Status: wartet auf Freigabe, kein Code.
- **Zwei Korrekturen an diesem Entwurf:**
  1. Das Custom-Binary liegt laut `crates/ssx3-plugin/src/workspace.rs:136-141`
     unter `target/game/ssx3-custom.exe`, nicht unter
     `target/ssx3-custom/ssx3-custom`.
  2. Code-Plugins außerhalb des Engine-Checkouts sind heute nicht baubar:
     `plugin.toml`/`Cargo.toml` des Plugins verweisen auf `../../crates/...`
     relativ zum Plugin-Ordner. Ein Plugin unter `<Config>/plugins/tricky`
     (dem im Entwurf vorgesehenen `paths.plugins`) löst diese Pfade ins Leere
     auf. `SSX3_PLUGIN_DIR` funktioniert für Daten-Plugins, für Code-Plugins
     nur mit Kopie unter `<Engine>/plugins/<id>` oder einem Upstream-Fix.
     **VERIFIZIERT (Cargo-Pfadauflösung, nicht gebaut)**
