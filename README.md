# mosaic-files

The file manager of **Mosaic**, a Linux phone shell with the look of Windows Phone 8.1 / 10 Mobile: the "Arquivos" app, with the phone and the SD card as locations, folder pages with turnstile transitions, a selection mode with checkboxes and the folder picker for moving and copying.

| Locations | Folder | Selecting | Properties |
|---|---|---|---|
| ![Locations](docs/screenshots/home.png) | ![Folder](docs/screenshots/folder.png) | ![Selecting](docs/screenshots/select.png) | ![Properties](docs/screenshots/properties.png) |

(Screenshots use demo data, `MOSAIC_FILES_DEMO=1`.)

## What works

- Locations: "Telefone" (the home folder) and every removable volume mounted under `/run/media/$USER` (one is "Cartão SD"; with several, each shows its volume name), each with "12,3 GB livres de 64 GB" and a thin bar in the accent colour. A card inserted while the app is open shows up within a few seconds.
- Folder pages: the path in the small caps title ("TELEFONE > DOCUMENTOS", the middle becomes "…" when deep), the folder name as the big header, and the list: a square with the type icon (accent coloured for folders), the name, and "12/03/2024 · 2,4 MB" under it. Hidden files (starting with a dot) are not shown.
- AppBar: "selecionar", "nova pasta", "classificar" (by name, date, size or type; folders always first, names compared without case or accents) and "localizar" (searches the current folder and the ones inside it as you type).
- Selection mode (also by pressing and holding an item): checkboxes slide in on the left; "compartilhar", "excluir", "mover", "copiar", and in the menu "selecionar tudo", "renomear" and "propriedades".
- Moving and copying: after "mover" or "copiar" the folder pages become the destination picker, with "mover aqui" / "copiar aqui", "nova pasta" and "cancelar" in the AppBar. A name that already exists in the destination gets a number ("foto (2).jpg"); nothing is overwritten. A folder can't go inside itself.
- Delete asks for confirmation. Inside the home folder items go to the freedesktop trash (`~/.local/share/Trash`), so they can be restored from another file manager; on removable volumes they are deleted.
- Copy, move and delete run on a worker thread, with the current item and a progress bar at the top of the screen.
- New folder and rename check the name as you type ("Já existe um item com esse nome.", characters that the SD card's FAT/exFAT refuses, names starting with a dot).
- Tapping a file opens it with `gio open` (or `xdg-open`). "compartilhar" attaches the selected files to a new e-mail with `xdg-email`.
- Opening a folder from another app: the `.desktop` file declares `inode/directory` and the app opens the folder given on the command line (a path or a `file://` URI).

## How it is organised

- `src/storage/`: the `Storage` trait with two implementations, `DiskStorage` (the real disk) and `DemoStorage` (an in-memory tree); `build_storage()` picks one from the environment.
- `src/ops.rs`: what the app does with any storage (unique names, copy/move/delete with progress, folder size, search).
- `src/names.rs`, `src/kind.rs`, `src/sort.rs`, `src/format.rs`, `src/breadcrumb.rs`, `src/uri.rs`: pure helpers (name validation, file type by extension, sorting, pt-BR sizes and dates, the title path).
- `src/view.rs`: the JSON the QML pages receive.
- `src/bridge.rs`: the `Files` QML element (cxx-qt).

`cargo test` runs the unit tests; the disk tests use their own folder under the system temporary directory.

Part of Mosaic — see [mosaic-shell](https://github.com/mateusseiboth/mosaic-shell), [mosaic-controls](https://github.com/mateusseiboth/mosaic-controls), [mosaic-settings](https://github.com/mateusseiboth/mosaic-settings) and [mosaic-greeter](https://github.com/mateusseiboth/mosaic-greeter).

## Building

Needs Rust, Qt 6 (Base, Declarative) and [mosaic-controls](https://github.com/mateusseiboth/mosaic-controls) next to this repository:

```sh
git clone https://github.com/mateusseiboth/mosaic-controls
git clone https://github.com/mateusseiboth/mosaic-files
cd mosaic-files
cargo run                                   # your files
MOSAIC_FILES_DEMO=1 cargo run               # made-up files in memory, nothing on disk is touched
MOSAIC_FILES_DEMO=1 cargo run -- --screenshots=docs/screenshots
```

Install `target/release/mosaic-files` in `PATH` and `dist/org.mosaic.Files.desktop` in `/usr/share/applications`.

## Not affiliated with Microsoft

Independent project inspired by the Windows Phone design; not affiliated with or endorsed by Microsoft. Windows Phone is a trademark of Microsoft Corporation.

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).
