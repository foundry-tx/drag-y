<p align="center">
  <img src="docs/logo.png" alt="Drag-y logo" width="128">
</p>

<h1 align="center">Drag-y</h1>

<p align="center">
  Pull one chapter out of a book.<br>
  A small native desktop app (Rust, no Electron, no browser) that turns a PDF or EPUB into one PDF per chapter.
</p>

<p align="center">
  <img src="docs/demo.gif" alt="Drag-y: add a book, check the chapters, download" width="860">
</p>

- Drop a book on the window (or **Choose a file…**, or `drag-y book.pdf`).
- It reads the book's bookmarks / table of contents. PDFs without any are scanned for "Chapter N" headings.
- The **book map** shows every chapter as a segment sized by its pages. Hover a segment or a row and both light up; click a segment to include or skip that chapter.
- Each chapter card shows a picture of its first page. Type in **Search chapters** to filter long lists.
- A chapter that is a big part of the book and has sections bookmarked inside it (for example "Eleven Talks") is opened into its sections automatically. Any card with sections inside also has a **Split** button.
- Edit titles and page ranges in the list. **Download** on a card saves just that chapter; **Download N chapters** (always visible at the bottom) saves everything included.
- Files are saved as `01 - Title.pdf`, `02 - Title.pdf`, … in a folder next to the book (changeable).

## Download

Get the installer for your computer from the [latest release](https://github.com/foundry-tx/drag-y/releases/latest):

| System | File | How to install |
| --- | --- | --- |
| Windows | `drag-y_<version>_x64-setup.exe` | Double-click it. |
| macOS (Apple silicon) | `Drag-y_<version>_aarch64.dmg` | Open it and drag Drag-y into Applications. |
| Linux, any distro | `Drag-y-<version>-x86_64.AppImage` | Make it executable (`chmod +x`) and double-click it. |
| Linux, Debian / Ubuntu | `drag-y_<version>_amd64.deb` | Double-click it, or `sudo apt install ./drag-y_*.deb`. |
| Android 8.0+ (64-bit phone or tablet) | `Drag-y-<version>-android-arm64.apk` | Open it on the phone and allow installs from your browser or file manager when asked. |

The installers are not code-signed yet, so the first launch shows a warning:
- **Windows:** SmartScreen says "Windows protected your PC". Click **More info**, then **Run anyway**.
- **macOS:** it says the app can't be checked. Right-click Drag-y, choose **Open**, then **Open** again.

Android notes (the Android build is new and has only been built in CI, not yet tried on a real device):
- The APK is **debug-signed**: it is signed with a public debug key, not a private release key, so Android and Play Protect may warn about it, and it is not suitable for the Play Store. Later APKs are signed with the same key, so they install over earlier ones.
- Tap **Open** to pick a PDF or EPUB (or share one to Drag-y from another app). When you press **Download**, Android asks where to save: a save dialog for one chapter, a folder picker for several (Drag-y makes a new folder inside the one you pick).
- 64-bit ARM only (nearly every phone since 2017). Not available: 32-bit ARM, x86 emulators.

Not available yet: Macs with an Intel chip (build it from source below).

## Build and install from source (Linux, no sudo)

```bash
./install.sh                     # app menu entry
./install.sh --desktop-shortcut  # plus an icon on the Desktop
./uninstall.sh                   # remove everything
```

Needs Rust (`cargo`), a C compiler and `clang` to build. The result is one self-contained binary
(`target/release/drag-y`, ~20 MB) with the PDF engine ([MuPDF](https://mupdf.com)) built in.

## Build the Android app

CI does this on every release (`android` job in `.github/workflows/build.yml`). To do it yourself you need Rust with
the `aarch64-linux-android` target, the Android NDK (r27), JDK 17, Gradle 8.11, [`cargo-ndk`](https://github.com/bbqsrc/cargo-ndk) and `clang`/`libclang` on the host:

```bash
cargo ndk -t arm64-v8a -P 26 -o android/app/src/main/jniLibs build --release --lib
cp $ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/sysroot/usr/lib/aarch64-linux-android/libc++_shared.so android/app/src/main/jniLibs/arm64-v8a/
gradle -p android assembleRelease     # -> android/app/build/outputs/apk/release/app-release.apk
```

The app is the same Rust code as on desktop (`src/app.rs`). `src/android.rs` plus the small `MainActivity.java`
replace the desktop file dialogs with Android's system file picker.

## Develop

```bash
cargo test --release     # unit tests + end-to-end tests on the PDFs/EPUB in tests/fixtures
cargo run --release
```

Notes
- Page numbers are physical pages (page 1 = first page of the file), not the numbers printed on the pages.
- Chapters are assumed to start on a new page; a chapter that starts mid-page is cut at the page before it.
- EPUBs are rendered to A5 PDF pages first. Password-protected PDFs and DRM-locked EPUBs can't be opened.
- `Document::convert_to_pdf` in the `mupdf` crate (0.8) corrupts memory intermittently, so EPUB conversion
  goes through MuPDF's document writer instead (see `write_pdf` in `src/engine/epub.rs`).

The app starts in dark mode; the round half-moon button switches theme. `CHAPTER_SPLITTER_THEME=light` or `system` sets the starting theme.

## Code layout
- `src/engine/pdf.rs`: the PDF engine (bookmarks, heading detection, cutting pages, page pictures).
- `src/engine/epub.rs`: the EPUB engine (lays an EPUB out and renders it to a PDF for the PDF engine).
- `src/engine/mod.rs`: shared model, chapter building, file names, saving.
- `assets/logo.svg`: the logo; `icon.png`, `icon64.rgba`, `logo96.rgba` are rendered from it.

## License

Drag-y is free software under the **GNU Affero General Public License v3.0 or later**: see [`LICENSE`](LICENSE).
The AGPL comes from the PDF engine, MuPDF, which Drag-y builds in. Fonts, libraries and everything else it
uses, with their licenses, are listed in [`THIRD-PARTY-LICENSES.md`](THIRD-PARTY-LICENSES.md).
The fonts (Instrument Serif, Inter, Caveat) are under the SIL Open Font License 1.1: [`assets/fonts/OFL.txt`](assets/fonts/OFL.txt).
