# trait-template

What `cargo horizon-mod new --template native --horizon <commit>` writes (flat package, Horizon f1bb66f),
with placeholders: `{{mod_id}}`, `{{name}}`, `{{side}}`, `{{horizon_commit}}` and `{{mixins_commit}}` (40-hex pins).

Layout:
- `horizon-mod.toml`: id, name, version, `api = "0.2"`, side, capabilities, `[native] game/horizon/mixins`.
- `Cargo.toml`: crate `mod-<id>`, path dependency `horizon-mod-api` under `.horizon/sdk/api/`.
- `src/lib.rs`: `#[mod_api::horizon_mod] impl Hooks for Mod`, one method per hook.
- `assets/<id>/lang/en_us.json`, `data/`: content, as in a content mod.
- `.gitignore`: `/target`, `/.horizon`.

Build: `horizon-launcher native-build <folder> --instance <instance> --trust-native-code`.
jport verify --cargo-check / --test stage the package at `.horizon/sdk/api` -> the pinned SDK (see jport_verify.py).
Source: crates/cargo-horizon-mod/template/ at f1bb66f.
