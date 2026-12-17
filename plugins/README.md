# Plugins

Engine plugins for [ssx3-decomp](https://github.com/andersfischernielsen/ssx3-decomp),
the native port of SSX 3. Most launcher features need one of them: the board
editor, the records, the fresh menus, Tricky's music and HUD. They live here so
that the launcher and the plugins change together and share one release.

| Plugin | What it brings | Launcher | State |
| --- | --- | --- | --- |
| [`fresh-menu`](fresh-menu/) | SSX 3's menus in fresher colours and sharper pictures | Menu tab | In use |
| [`tricky-records`](tricky-records/) | Best times and high scores of every course, with rider and medal, in a file beside the memory card. The id keeps its old name so existing record files stay valid. | Records beside the save cards | In use |
| [`custom-boards`](custom-boards/) | Boards designed in the board editor, owned and equippable in the game | BOARDS tab | In use |
| [`tricky-music`](tricky-music/) | SSX Tricky's music, on its courses, everywhere or in the radio | Tricky tab | `[local]`: needs the engine's plugin sound API (`docs/upstream/2026-12-14-plugin-extra-voices.md`) |
| [`tricky-hud`](tricky-hud/) | SSX Tricky's HUD: meter, TRICKY letters, trick pill, font | Tricky tab | Work in progress |

The SSX Tricky courses themselves are
[npiriou's plugin](https://github.com/npiriou/ssx3-decomp-more); the launcher
fetches it at a pinned commit. The plugins here work with it and without it.

## No game data

Nothing here comes from a game. Every plugin makes its content on your machine
from your own discs (SSX 3, and SSX Tricky for the `tricky-*` plugins, USA)
and writes it to the engine's cache folder. The launcher writes the board
designs. `fresh-menu/assets/logo.png` (the SSX 3 logo, EA artwork) is kept out
of git on purpose; see `fresh-menu/README.md`.

## Use

The launcher carries these plugins in its binary and puts them into
`<engine>/plugins/<id>` on start and after every engine build. A copy it made
holds a `.s2x3-bundle` mark and is replaced when the launcher's files differ;
a folder or link it did not make is left alone. A plugin that needs an engine
feature the checkout lacks (today `tricky-music`, which needs plugin sound) is
not installed, so the custom front end still builds.

They are not engine code and are not built by this workspace. To work on one,
link its folder into `plugins/` of your ssx3-decomp checkout under its own
name (the launcher then keeps out of it), then:

```sh
ln -s "$PWD/plugins/fresh-menu" ~/Projects/ssx3/ssx3-decomp/plugins/fresh-menu
ssx3 plugins prepare fresh-menu   # makes the content from your disc
ssx3 plugins build                # a front end with the plugins' code
```

`ssx3 plugins list` shows what a plugin still needs.

## License

MIT (see [LICENSE](LICENSE)), for the plugins in this folder; the rest of
s2X3 is GPL-3.0-or-later. SSX is a trademark of Electronic Arts; this project
is not affiliated with or endorsed by EA.
