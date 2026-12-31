# Third-Party Licenses & Notices

AccuGB is licensed under the **GNU General Public License v3.0**.  
Below is a list of the open-source libraries and components shipped or used in AccuGB, along with their licenses and upstream repositories.

## Rust Crates (Direct Dependencies)

| Crate | Version | License | Upstream |
| :--- | :--- | :--- | :--- |
| `cpal` | 0.18.2 | Apache-2.0 | https://github.com/RustAudio/cpal |
| `eframe` | 0.35.0 | MIT OR Apache-2.0 | https://github.com/emilk/egui |
| `gilrs` | 0.11.2 | Apache-2.0 / MIT | https://gitlab.com/gilrs-project/gilrs |
| `image` | 0.25.10 | MIT OR Apache-2.0 | https://github.com/image-rs/image |
| `nokhwa` | 0.10.11 | MIT OR Apache-2.0 | https://crates.io/crates/nokhwa |
| `rfd` | 0.18.0 | MIT | https://github.com/PolyMeilex/rfd |
| `wgpu` | 29.0.4 | MIT OR Apache-2.0 | https://github.com/gfx-rs/wgpu |
| `winres` (build, Windows) | 0.1.12 | MIT | https://crates.io/crates/winres |
| `zip` | 2.6.1 | MIT | https://github.com/zip-rs/zip-rs |

Transitive dependencies are resolved by Cargo; see `Cargo.lock` for the exact resolved versions and their respective licenses.

## C Libraries

| Library | Version | License | Upstream |
| :--- | :--- | :--- | :--- |
| `rcheevos` | 12.5.0 (vendored in `third_party/rcheevos`) | MIT | https://github.com/RetroAchievements/rcheevos |

## Assets & Fonts

* **Early GameBoy** (`assets/fonts/Early Gameboy.ttf`) by **Jimmy Campbell** - https://www.dafont.com/early-gameboy.font

## Hardware References & Test Suites

* **SameBoy** (LIJI32) - hardware behavior reference used during development; no code is copied. Clean-room boot ROMs were written for this project.
* **Pan Docs** (GBDev community) - Game Boy hardware documentation.
* **Mooneye GB test suite** (Gekkio), **Blargg test ROMs**, **Mealybug tests** (Matt Currie), **SameSuite**, **AX6** and other community test ROMs - used locally for accuracy testing; no test ROMs are shipped with AccuGB.
