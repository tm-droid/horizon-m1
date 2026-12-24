# Contributing to Horizon M1

Fixes, ideas and test reports are welcome. You don't need to write Rust to help: the installer is zsh, the converter
is Python, and reports from Macs other than an 8 GB M1 Air are useful on their own.

## Where a change belongs

| You want to change | Where it goes |
|---|---|
| The installer, updater or uninstaller | `dist/`, `install.sh` (this repo) |
| The resource pack and shader converter | `tools/horizon_converter_*.py`, `tests/` (this repo) |
| M1 tuning patches | `outputs/horizon-native/<fix>/` (this repo) |
| The install page | `site/` (this repo) |
| The game itself, on every platform | [horizon-rust/horizon](https://github.com/horizon-rust/horizon), which has its own rules |
| One of the included mods | That mod's own repository, listed in `mods.lock.tsv` |

For a small fix, open a pull request directly. For anything bigger, open an
[idea](https://github.com/tm-droid/horizon-m1/issues/new?template=idea.yml) first, so nobody does work that can't be
merged.

## Run the checks

These are the checks CI runs. They need no Horizon install and don't touch your own game folder.

Installer, updater and uninstaller, in throwaway folders (about a minute, macOS only):

```sh
HM1_TEST_STUB=1 zsh tests/installer/run.zsh
```

Converter (a few seconds, Python 3):

```sh
cd tests && python3 -m unittest test_horizon_convert test_horizon_converter_carry test_horizon_converter_cem \
  test_horizon_converter_mods test_horizon_converter_packs test_horizon_converter_prune \
  test_horizon_converter_review test_horizon_converter_settings test_horizon_fresh_flight test_horizon_prepare
```

Syntax of a script you changed:

```sh
zsh -n dist/install.command
```

## Pull requests

- One change per pull request. Say what was wrong and how you checked the fix.
- Add or extend a test when you change the installer or the converter.
- For a performance change, give numbers from before and after, with your chip, memory and macOS version.
- For anything you can see in the game, add a screenshot from before and after.
- This repo is public. Leave out account files, server lists, logs, email addresses and paths with your user name. CI
  looks for the common ones.
- Never add Minecraft's own files, or packs and mods whose license doesn't allow sharing them.

Contributions are under LGPL-3.0, like the rest of the repo ([LICENSE](LICENSE)).

## Security

Report security problems [privately](https://github.com/tm-droid/horizon-m1/security/advisories/new), not in an issue.
