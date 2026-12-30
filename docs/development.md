# Development

You need Node 24, pnpm, Rust 1.94 or newer, and the [system packages Tauri needs](https://v2.tauri.app/start/prerequisites/).

```sh
pnpm install
pnpm tauri dev      # the app, with live reload
pnpm test           # page logic
pnpm build          # type-check and build the page
cd src-tauri && cargo test
```

`cargo test` also writes the TypeScript types in `src/lib/bindings`. Run it after you change a type that the page uses.

To work on the help from Claude without a key, set `KOBO_CLAUDE_SERVER` to the address of a stand-in. Only development builds look at it; `src-tauri/tests/claude.rs` shows what it has to answer.

| Folder | What is in it |
| --- | --- |
| `src/pages`, `src/components` | The page: React, TanStack Router, Query, Table and Virtual, Base UI, StyleX, Pragmatic drag and drop |
| `src/lib/design.ts` | What dropping, moving and grouping do to a report's design |
| `src-tauri/src/kobo` | KoboToolbox: requests, forms and answers. All of them go through Rust, because KoboToolbox does not accept requests from a web page |
| `src-tauri/src/report` | From submissions and a design to values, and recognising columns and the fields people write themselves. `writing.rs` says how dates and amounts are written in which country |
| `src-tauri/src/docx` | Finding the blanks and repeated parts of Word files, filling them, and making a template of a finished letter |
| `src-tauri/src/xlsx` | Reading and filling Excel files. Everything the app does not touch is kept as it was |
| `src-tauri/src/ai.rs` | What Claude is asked, and its answers. `core/help.rs` says what is sent, `report/facts.rs` which answers belong to a draft |
| `src-tauri/src/core.rs` | What the app can do; `commands.rs` offers it to the page |

Formulas are moved and calculated with [Formualizer](https://www.formualizer.dev/).

## Releases and updates

Installed apps look for a new version when they start and every six hours, and offer it in the app. They install only downloads signed with the project's key.

Once, before the first release:

1. Push this project to a **public** GitHub repository. Apps cannot download updates from a private one.
2. Add the contents of the private key file as a repository secret called `TAURI_SIGNING_PRIVATE_KEY`. If the key has a password, add it as `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.

Keep a safe copy of that key. Without it, apps that are already installed can never be updated again. The matching public key is in `src-tauri/tauri.conf.json`.

For every release:

1. Raise `version` in `package.json`, and write what is new in `CHANGELOG.md` under a heading with the same version. Installed apps show that text as it is, so write it without bold words, links or tables.
2. Commit, then push a tag with the same version, such as `v0.1.0`.
3. GitHub tests the app, makes a draft release with that text and builds the app for Windows, macOS and Linux. Try it, then publish it. Installed apps find it from then on.

The installers are not signed with a Windows or Apple certificate, so both systems show a warning the first time the app is opened.

### The old name

Up to version 0.1.1 the app was called Kobo Excel Builder, and this repository `kobo_xlsx_builder`. Installed apps look for updates at that old address, and GitHub sends them here. So never make a repository with the old name.

Two things keep the old name, because people would lose their reports and their token without it: `identifier` in `src-tauri/tauri.conf.json`, and `SERVICE` in `src-tauri/src/secrets.rs`.

The files in `src-tauri/old-name` let the new app take the place of the old one. On Windows, the installer moves the shortcuts and removes the old app; without that, nothing would open the new one after an update. On Linux, the old command opens the new app, because the old one starts itself again that way after an update. macOS needs nothing: an update keeps the file name of the app.

### Arch Linux

`pnpm tauri build --bundles pacman` writes a `PKGBUILD` and an archive to `src-tauri/target/release/bundle/pacman`. Run `makepkg -si` there to make and install the package. For a release, `.github/arch-package.sh` does this in a clean Arch Linux and also starts the app once.

## Pictures

The pictures in `docs/images` show made-up people and an office that does not exist. Never use real submissions for new ones.
