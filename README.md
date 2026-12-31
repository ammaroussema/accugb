# <img src="assets/accugb.png" width="48" height="48" alt=""> AccuGB

a hardware-accurate Game Boy / Game Boy Color emulator written in rust!

## Features

- **cycle-accurate SM83 cpu** - all opcodes and addressing modes, interrupts, halt/stop bugs, dma and open-bus edge cases
- **dot-accurate ppu** - background/sprites/window rendering with the lcdc, wx and fetcher glitches, accurate vblank/stat timing
- **accurate apu** - all four channels with envelope/sweep/noise quirks, pcm read window, revision-specific behavior
- passes **a big 158-test accuracy suite (Mooneye acceptance + Blargg + AX6)** and **all 69 SameSuite APU tests**!
- **every hardware revision, distinctly modeled**: DMG, DMG-0, MGB, SGB, SGB2, CGB-0/A/B/C/D/E and AGB including per-revision apu/ppu quirks!
- **MBC1/2/3/5/6/7, MMM01, M161, HuC1, HuC3, EMS, Wisdom Tree, Tama5 and PocketCam** support!
- **.gb, .gbc, .bin, .gbs and .zip roms**, battery-backed ram and MBC3 RTC!
- **save states** - internal bit-exact snapshots plus **BESS** import/export for cross-emulator exchange!
- **TAS tools** - `.acgb` (text), `.acgbin` (binary) and `.bk2` (BizHawk) movies with bulletproof savestates, frame advance (with skip-lag), slow motion/fast forward, rewind, autofire, auto-hold, macros, branches tree, input editor, chapters, subtitles, RAM Search/Watch (with pinnable Live Watch HUD overlay), AVI/MP4 (FFmpeg) export, and a built-in Lua-subset scripting window! (see [src/movie-format.md](src/movie-format.md)!)
- **serial link play** over TCP/IP (host or join by ip:port)!
- **WorkBoy support** - full serial protocol device with keyboard input and its rtc clock!
- **Game Boy Printer** support - print jobs saved as images!
- **Pocket Camera capture** from your webcam, an image file, or a built-in scene!
- **SGB/SGB2 borders and palettes**, cheats, debugger/disassembler/ppu viewer windows (with RGBDS/WLA-DX `.sym` symbols, trace filter, and conditional breakpoints!)
- **video options**: themes, lcd color palettes, filters, shaders (dot matrix glow, gbc subpixel, crt scanlines), frame blending, pixel aspect ratio, hi-res (gb_colors) modes
- **audio options**: volume control, WAV recording, and selectable high-pass filter modes (accurate / preserve waveform / off)
- **gamepads** and fully remappable keyboard input, hotkeys

### Platforms
- **windows** — x64, x86 (32-bit) and ARM64
- **linux** — x64 and ARM64
- **macOS** — x64 and ARM64 (Apple Silicon)

## Building

### windows
```sh
cargo build --release --target x86_64-pc-windows-msvc    # windows x64 release
cargo build --release --target i686-pc-windows-msvc      # windows x86 (32-bit) release
cargo build --release --target aarch64-pc-windows-msvc   # windows ARM64 release
cargo build --target x86_64-pc-windows-msvc              # windows x64 debug
```
or use the custom package builder!!
```sh
./package-release.ps1    # one profile (release/debug/x32/arm64/...) -> zipped release in target/
./ver_packager.ps1       # all windows arches -> accugbreleases/ (-IncludeLinux/-IncludeMac for those too)
```

### macOS
```sh
cargo build --release
```
(requires the Xcode Command Line Tools for the linker/SDK)

### linux
```sh
cargo build --release
```


output binaries are usually inside the `target` folder!!

## Dependencies

**windows**: none!!!

**linux**:
- `libasound2-dev`
- `libudev-dev`
- `libgtk-3-dev`
- `libwayland-dev`
- `libxkbcommon-dev`
- `libv4l-dev`

```sh
sudo apt install libasound2-dev libudev-dev libgtk-3-dev libwayland-dev libxkbcommon-dev libv4l-dev libssl-dev
```

**macOS**: none beyond the Xcode Command Line Tools!!!

## Usage

launch AccuGB and use the menu to open a valid rom file (`.gb`, `.gbc`, `.bin`, `.gbs`, `.zip`)!
release zips also include a `bootroms/` folder with the generated boot rom binaries (`dmg.bin`, `dmg0.bin`, `mgb.bin`, `sgb.bin`, `sgb2.bin`, `cgb0.bin`, `cgb.bin`, `cgbE.bin`, `agb.bin`, `agb0.bin`) — they're embedded in the exe for Boot ROMs mode, and handy if you prefer Custom boot mode!
if you have feedback or ideas, feel free to send them through github!

## Credits
- [Oussema Ammar](https://github.com/ammaroussema): hello! this is me! i made the emulator :D
- [SameBoy](https://github.com/LIJI32/SameBoy): invaluable hardware-behavior reference while making this emulator!!!
- [Pan Docs / GBDev](https://gbdev.io/pandocs/): the best game boy hardware documentation out there!
- [Gekkio](https://github.com/Gekkio/mooneye-gb): mooneye test roms were the backbone of this emulator's accuracy testing!
- [Blargg](https://github.com/Anselmo1776346/blargg-test-roms): blargg's classic cpu/instruction timing tests!
- [Matt Currie](https://github.com/mattcurrie/mealybug-tests): mealybug tearing tests for ppu accuracy!
- [Jimmy Campbell](https://www.dafont.com/early-gameboy.font): creator of the Early GameBoy font used for the UI!

## License, Privacy & Transparency
- **monetization:** accugb is 100% free and open-source software with no paid tiers, ads, or in-app purchases!!!
- **license:** licensed under the GNU General Public License v3.0!!
- **third-party notices:** see [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md) for all shipped libraries, licenses, and upstream links!!
- **privacy policy:** see [PRIVACY.md](PRIVACY.md) for local storage, network use (link play only), data retention, and GDPR details!!
