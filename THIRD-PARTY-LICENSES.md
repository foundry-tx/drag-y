# Third-party licenses

Drag-y itself is licensed under the **GNU Affero General Public License v3.0 or later** (see `LICENSE`).
It has to be: the PDF engine, [MuPDF](https://mupdf.com) (through the `mupdf` Rust crate), is AGPL-3.0, and Drag-y
links it into the program. MuPDF is also sold under a commercial license by Artifex Software; that is the way
to use it without the AGPL's terms.

Everything below is compatible with that and is used under its own license.

## PDF and EPUB engine

| Component | License | Notes |
| --- | --- | --- |
| MuPDF (`mupdf-sys` 0.8.0) | AGPL-3.0-or-later | Artifex Software. Built from source into the binary. |
| `mupdf` Rust bindings 0.8.0 | AGPL-3.0 | https://github.com/messense/mupdf-rs |

MuPDF also builds in libraries of its own that ship under `mupdf-sys/mupdf/thirdparty`, each with its own license:
FreeType (FreeType License or GPL-2.0), HarfBuzz (MIT), jbig2dec (AGPL-3.0), lcms2 (MIT), libjpeg (IJG), OpenJPEG (BSD-2-Clause),
zlib (Zlib), brotli (MIT), mujs (ISC), gumbo-parser (Apache-2.0), extract (AGPL-3.0), zint (BSD-3-Clause),
zxing-cpp and tesseract (Apache-2.0), leptonica (BSD-2-Clause). Which of these end up in a given build depends on MuPDF's build settings.

## Fonts (embedded in the program, `assets/fonts/`)

| Font | License | Copyright |
| --- | --- | --- |
| Instrument Serif | SIL OFL 1.1 | 2022 The Instrument Serif Project Authors |
| Inter | SIL OFL 1.1 | 2016 The Inter Project Authors |
| Caveat | SIL OFL 1.1 | 2014 The Caveat Project Authors |

The license text is in `assets/fonts/OFL.txt`. egui also bundles its own fallback fonts (Hack, Ubuntu, Noto Emoji and an
icon font) under OFL-1.1, Ubuntu-font-1.0 and MIT; they come with the `epaint_default_fonts` crate listed below.

## Logo and artwork

`assets/logo.svg`, `docs/logo.png` and the icon files were drawn for this project and are covered by the project license.

## Rust crates

The crates linked into the program, taken from `cargo tree` (name, version, license expression from each crate's metadata).
The full license texts ship with each crate on crates.io.

| Crate | Version | License |
| --- | --- | --- |
| accesskit | 0.25.2 | MIT OR Apache-2.0 |
| adler2 | 2.0.1 | 0BSD OR MIT OR Apache-2.0 |
| ahash | 0.8.17 | MIT OR Apache-2.0 |
| aho-corasick | 1.1.5 | Unlicense OR MIT |
| anyhow | 1.0.105 | MIT OR Apache-2.0 |
| arrayvec | 0.7.9 | MIT OR Apache-2.0 |
| as-raw-xcb-connection | 1.0.1 | MIT OR Apache-2.0 |
| bitflags | 2.13.2 | MIT OR Apache-2.0 |
| bytemuck | 1.25.2 | Zlib OR Apache-2.0 OR MIT |
| bytemuck_derive | 1.12.1 | Zlib OR Apache-2.0 OR MIT |
| byteorder | 1.5.1 | Unlicense OR MIT |
| byteorder-lite | 0.1.0 | Unlicense OR MIT |
| calloop | 0.13.0 | MIT |
| calloop-wayland-source | 0.3.0 | MIT |
| cfg-if | 1.0.5 | MIT OR Apache-2.0 |
| color | 0.3.3 | Apache-2.0 OR MIT |
| crc32fast | 1.5.6 | MIT OR Apache-2.0 |
| cursor-icon | 1.2.0 | MIT OR Apache-2.0 OR Zlib |
| dirs | 6.0.0 | MIT OR Apache-2.0 |
| dirs-sys | 0.5.0 | MIT OR Apache-2.0 |
| dlib | 0.5.3 | MIT |
| document-features | 0.2.12 | MIT OR Apache-2.0 |
| downcast-rs | 1.2.1 | MIT/Apache-2.0 |
| dpi | 0.1.2 | Apache-2.0 AND MIT |
| ecolor | 0.38.1 | MIT OR Apache-2.0 |
| eframe | 0.38.1 | MIT OR Apache-2.0 |
| egui | 0.38.1 | MIT OR Apache-2.0 |
| egui-winit | 0.38.1 | MIT OR Apache-2.0 |
| egui_glow | 0.38.1 | MIT OR Apache-2.0 |
| either | 1.19.0 | MIT OR Apache-2.0 |
| emath | 0.38.1 | MIT OR Apache-2.0 |
| epaint | 0.38.1 | MIT OR Apache-2.0 |
| epaint_default_fonts | 0.38.1 | (MIT OR Apache-2.0) AND OFL-1.1 AND Ubuntu-font-1.0 |
| euclid | 0.22.14 | MIT OR Apache-2.0 |
| fdeflate | 0.3.7 | MIT OR Apache-2.0 |
| fearless_simd | 1.4.0 | Apache-2.0 OR MIT |
| fearless_simd_macros | 0.1.0 | Apache-2.0 OR MIT |
| flate2 | 1.1.11 | MIT OR Apache-2.0 |
| float-ord | 0.3.2 | MIT / Apache-2.0 |
| foldhash | 0.2.0 | Zlib |
| font-kit | 0.14.3 | MIT OR Apache-2.0 |
| font-types | 0.12.7 | MIT OR Apache-2.0 |
| freetype-sys | 0.20.1 | MIT |
| gethostname | 1.1.0 | Apache-2.0 |
| getrandom | 0.4.4 | MIT OR Apache-2.0 |
| glow | 0.17.0 | MIT OR Apache-2.0 OR Zlib |
| glutin | 0.32.3 | Apache-2.0 |
| glutin-winit | 0.5.0 | MIT |
| glutin_egl_sys | 0.7.1 | Apache-2.0 |
| glutin_glx_sys | 0.6.1 | Apache-2.0 |
| guillotiere | 0.7.0 | MIT/Apache-2.0 |
| harfrust | 0.15.0 | MIT |
| hashbrown | 0.17.2 | MIT OR Apache-2.0 |
| image | 0.25.10 | MIT OR Apache-2.0 |
| itertools | 0.15.0 | MIT OR Apache-2.0 |
| kurbo | 0.13.2 | Apache-2.0 OR MIT |
| lazy_static | 1.5.1 | MIT OR Apache-2.0 |
| libc | 0.2.192 | MIT OR Apache-2.0 |
| libloading | 0.8.9 | ISC |
| linebender_resource_handle | 0.1.1 | Apache-2.0 OR MIT |
| linux-raw-sys | 0.12.1 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT |
| linux-raw-sys | 0.4.15 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT |
| litrs | 1.1.0 | MIT OR Apache-2.0 |
| lock_api | 0.4.14 | MIT OR Apache-2.0 |
| log | 0.4.35 | MIT OR Apache-2.0 |
| memchr | 2.8.4 | Unlicense OR MIT |
| memmap2 | 0.9.12 | MIT OR Apache-2.0 |
| miniz_oxide | 0.8.9 | MIT OR Zlib OR Apache-2.0 |
| miniz_oxide | 0.9.1 | MIT OR Zlib OR Apache-2.0 |
| moxcms | 0.8.2 | BSD-3-Clause OR Apache-2.0 |
| mupdf | 0.8.0 | AGPL-3.0 |
| mupdf-sys | 0.8.0 | AGPL-3.0 |
| nohash-hasher | 0.2.0 | Apache-2.0 OR MIT |
| num-traits | 0.2.19 | MIT OR Apache-2.0 |
| once_cell | 1.21.4 | MIT OR Apache-2.0 |
| option-ext | 0.2.0 | MPL-2.0 |
| parking_lot | 0.12.5 | MIT OR Apache-2.0 |
| parking_lot_core | 0.9.12 | MIT OR Apache-2.0 |
| pathfinder_geometry | 0.5.1 | MIT/Apache-2.0 |
| pathfinder_simd | 0.5.7 | MIT OR Apache-2.0 |
| peniko | 0.6.1 | Apache-2.0 OR MIT |
| percent-encoding | 2.3.2 | MIT OR Apache-2.0 |
| pin-project-lite | 0.2.19 | Apache-2.0 OR MIT |
| png | 0.18.1 | MIT OR Apache-2.0 |
| polling | 3.12.0 | Apache-2.0 OR MIT |
| pollster | 1.0.3 | MIT OR Apache-2.0 |
| polycool | 0.4.0 | MIT OR Apache-2.0 |
| proc-macro2 | 1.0.107 | MIT OR Apache-2.0 |
| profiling | 1.0.18 | MIT OR Apache-2.0 |
| pxfm | 0.2.2 | BSD-3-Clause OR Apache-2.0 |
| quick-xml | 0.41.0 | MIT |
| quote | 1.0.47 | MIT OR Apache-2.0 |
| raw-window-handle | 0.6.2 | MIT OR Apache-2.0 OR Zlib |
| read-fonts | 0.46.0 | MIT OR Apache-2.0 |
| regex | 1.13.2 | MIT OR Apache-2.0 |
| regex-automata | 0.4.19 | MIT OR Apache-2.0 |
| regex-syntax | 0.8.12 | MIT OR Apache-2.0 |
| rfd | 0.18.0 | MIT |
| rustix | 0.38.44 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT |
| rustix | 1.1.7 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT |
| same-file | 1.0.6 | Unlicense/MIT |
| scoped-tls | 1.0.1 | MIT/Apache-2.0 |
| scopeguard | 1.2.0 | MIT OR Apache-2.0 |
| self_cell | 1.3.0 | Apache-2.0 OR GPL-2.0-only |
| simd-adler32 | 0.3.10 | MIT |
| skrifa | 0.49.0 | MIT OR Apache-2.0 |
| slab | 0.4.12 | MIT |
| smallvec | 1.16.7 | MIT OR Apache-2.0 |
| smithay-client-toolkit | 0.19.2 | MIT |
| smol_str | 0.2.2 | MIT OR Apache-2.0 |
| stable_deref_trait | 1.2.1 | MIT OR Apache-2.0 |
| static_assertions | 1.1.0 | MIT OR Apache-2.0 |
| syn | 2.0.119 | MIT OR Apache-2.0 |
| syn | 3.0.10 | MIT OR Apache-2.0 |
| synstructure | 0.14.0 | MIT |
| thiserror | 1.0.69 | MIT OR Apache-2.0 |
| thiserror | 2.0.21 | MIT OR Apache-2.0 |
| thiserror-impl | 1.0.69 | MIT OR Apache-2.0 |
| thiserror-impl | 2.0.21 | MIT OR Apache-2.0 |
| tracing | 0.1.45 | MIT |
| tracing-core | 0.1.37 | MIT |
| unicode-general-category | 1.1.0 | Apache-2.0 |
| unicode-ident | 1.0.27 | (MIT OR Apache-2.0) AND Unicode-3.0 |
| unicode-properties | 0.1.5 | (MIT OR Apache-2.0) AND Unicode-3.0 |
| unicode-segmentation | 1.14.0 | MIT OR Apache-2.0 |
| uuid | 1.29.3 | Apache-2.0 OR MIT |
| vello_common | 0.4.0 | Apache-2.0 OR MIT |
| vello_cpu | 0.4.0 | Apache-2.0 OR MIT |
| walkdir | 2.5.1 | Unlicense/MIT |
| wayland-backend | 0.3.17 | MIT |
| wayland-client | 0.31.15 | MIT |
| wayland-csd-frame | 0.3.0 | MIT |
| wayland-cursor | 0.31.14 | MIT |
| wayland-protocols | 0.32.13 | MIT |
| wayland-protocols-plasma | 0.3.12 | MIT |
| wayland-protocols-wlr | 0.3.12 | MIT |
| wayland-scanner | 0.31.11 | MIT |
| wayland-sys | 0.31.11 | MIT |
| web-time | 1.1.0 | MIT OR Apache-2.0 |
| winit | 0.30.13 | Apache-2.0 |
| x11-dl | 2.21.0 | MIT |
| x11rb | 0.13.2 | MIT OR Apache-2.0 |
| x11rb-protocol | 0.13.2 | MIT OR Apache-2.0 |
| xcursor | 0.3.12 | MIT |
| xkbcommon-dl | 0.4.2 | MIT |
| xkeysym | 0.2.1 | MIT OR Apache-2.0 OR Zlib |
| yeslogic-fontconfig-sys | 6.0.2 | MIT |
| yoke | 0.8.4 | Unicode-3.0 |
| yoke-derive | 0.8.4 | Unicode-3.0 |
| zerocopy | 0.8.66 | BSD-2-Clause OR Apache-2.0 OR MIT |
| zerocopy-derive | 0.8.66 | BSD-2-Clause OR Apache-2.0 OR MIT |
| zerofrom | 0.1.8 | Unicode-3.0 |
| zerofrom-derive | 0.1.8 | Unicode-3.0 |

153 crates. Regenerate with `cargo tree -e normal --prefix none --format "{p}|{l}"`.
