# Shared models across Turtlebox apps

Golden, CeeVee and Backer use the same local AI files, so a model is downloaded once.
Golden's copy of the rules is `crates/fin-ai/src/shared.rs` (the same code as CeeVee's
`ceevee-ai`; see CeeVee's `docs/SHARED_MODELS.md`).

- Folder: `<platform data dir>/studio.turtlebox/models` (macOS `~/Library/Application Support`, Windows `%APPDATA%`).
- On start Golden moves anything in its old private `models` folder into the shared one (`migrate_from`). A file already shared wins.
- After a model is installed or loaded, Golden records it in `.users/golden.json` (`register_use`).
- Removing a model goes through `release`, which deletes the file only when no other app lists it.
- The UI says "additional components" with the size and never names the model.
- Downloads still run through the Turtlebox Downloads panel.
