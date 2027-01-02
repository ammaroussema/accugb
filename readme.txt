--- AccuGB ---

a hardware-accurate Game Boy / Game Boy Color emulator written in rust!

--- Features ---

- cycle-accurate SM83 cpu - all opcodes and addressing modes, interrupts, halt/stop bugs, dma and open-bus edge cases
- dot-accurate ppu - background/sprites/window rendering with the lcdc, wx and fetcher glitches, accurate vblank/stat timing
- accurate apu - all four channels with envelope/sweep/noise quirks, pcm read window, revision-specific behavior
- passes a big 158-test accuracy suite (Mooneye acceptance + Blargg + AX6) and all 69 SameSuite APU tests!
- every hardware revision, distinctly modeled: DMG, DMG-0, MGB, SGB, SGB2, CGB-0/A/B/C/D/E and AGB including per-revision apu/ppu quirks!
- MBC1/2/3/5/6/7, MMM01, M161, HuC1, HuC3, EMS, Wisdom Tree, Tama5 and PocketCam support!
- .gb, .gbc, .bin, .gbs and .zip roms, battery-backed ram, MBC3 RTC (accurate or synced to system clock)
- save states - internal bit-exact snapshots plus BESS import/export for cross-emulator exchange!
- TAS tools - .acgb (text), .acgbin (binary) and .bk2 (BizHawk) movies with bulletproof savestates, frame advance (with skip-lag), slow motion/fast forward, rewind, autofire, auto-hold, macros, branches tree, input editor, chapters, subtitles, RAM Search/Watch (with pinnable Live Watch HUD overlay), AVI/MP4 (FFmpeg) export, and a built-in Lua-subset scripting window! (see src/movie-format.md!)
- serial link play over TCP/IP (host or join by ip:port)!
- WorkBoy support - full serial protocol device with keyboard input and its rtc clock!
- Game Boy Printer support - print jobs saved as images!
- Pocket Camera capture from your webcam, an image file, or a built-in synthetic scene!
- SGB/SGB2 borders and palettes, cheats, debugger/disassembler/ppu viewer windows (with RGBDS/WLA-DX .sym symbols, trace filter, and conditional breakpoints!)
- video options: themes, lcd color palettes, filters, shaders (dot matrix glow, gbc subpixel, crt scanlines), frame blending, pixel aspect ratio, hi-res (gb_colors) modes
- audio options: volume control, WAV recording, and selectable high-pass filter modes (accurate / preserve waveform / off)
- gamepads and fully remappable keyboard input, hotkeys

--- Usage ---

launch AccuGB and use the menu to open a valid rom file (.gb, .gbc, .bin, .gbs, .zip)!
if you have feedback or ideas, feel free to send them through github!

--- Changelog ---
- release 1.0.0: initial release!!
- release 1.0.1: revamped ui into seperate windows, added video filtering options and tas tools!
- release 1.0.2: added shaders, gbs player, wav audio recording, improved tas tools and tas support!
- release 1.0.3: added retroachievements support! (casual mode only for now) and more tas support!
- release 1.0.4: made a web, android and ios port of the emulator!

--- Credits ---
- [Oussema Ammar]: hello! this is me! i made the emulator :D
- [SameBoy]: invaluable hardware-behavior reference while making this emulator!!!
- [Pan Docs / GBDev]: the best game boy hardware documentation out there!!! 
- [Gekkio]: mooneye test roms were the backbone of this emulator's accuracy testing!
- [Blargg]: blargg's classic cpu/instruction timing tests!
- [Matt Currie]: mealybug tearing tests for ppu accuracy!
- [Jimmy Campbell]: creator of the Early GameBoy font used for the UI!
