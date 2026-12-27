# AccuGB Movie Format (`.acgb` / `.acgbin`)

This document specifies the `.acgb` and `.acgbin` file formats for the AccuGB emulator, along with
its embedded movie savestates and TAS sidecar formats.

| Extension | Encoding | Notes |
|-----------|----------|-------|
| `.acgb`   | text     | default, human-readable |
| `.acgbin` | binary   | compact, faster loading |

Both encodings are interchangeable and auto-detected on load (`Movie::from_bytes` checks for the
`ACGB_TEXT` header before falling back to binary `ACGB`).

## Text format (`.acgb`)

UTF-8 text, `\n`-terminated lines. Blank lines and lines whose first non-whitespace character is
`#` are ignored. Section and field keys are case-sensitive.

### Magic and headers

The first line must be `ACGB_TEXT`, followed by single-line header fields (`key value`):

| Field | Example | Meaning |
|-------|---------|---------|
| `[format]` | `3` | Format version (must equal `3`). |
| `[emulator]` | `AccuGB 1.0.1` | Emulator + version that created the movie. |
| `[romCrc32]` | `1A2B3C4D` | ROM CRC32 in uppercase hex (8 digits). |
| `[romSize]` | `1048576` | ROM size in bytes. |
| `[rerecords]` | `12` | Number of re-records saved while authoring. |
| `[author]` | `oussema` | Author name. |
| `[console]` | `0` | `0=Auto`, `1=DMG`, `2=SGB`, `3=CGB`, `4=AGB`. |
| `[revision]` | `1` | Hardware revision enum index. |
| `[bootMode]` | `0` | Boot ROM mode index. |
| `[enableIntro]` | `0` | `1` = intro enabled, `0` = disabled. |
| `[rtcMode]` | `0` | RTC mode index (`1` = sync to system clock). |
| `[rtcSeed]` | `0` | Initial RTC seed (`u64`). |
| `[allowOpposites]` | `1` | `1` = allow simultaneous opposite directions. |
| `[mouseTilt]` | `1` | `1` = mouse accelerometer tilt enabled. |
| `[sgbBorder]` | `1` | `1` = SGB border enabled. |
| `[disableSgbColors]` | `0` | `1` = SGB color palettes disabled. |
| `[totalFrames]` | `1200` | Total number of P1 input frames. |

### `[frames]` section

Introduced by `[frames]`. Only frames with at least one button pressed are written (omitted frames
default to all buttons released):

```
|FRAMEHEX|RLUDABST|
|FRAMEHEX|RLUDABST|P2|P3|P4|
```

- `FRAMEHEX` is the 0-based frame index in **hexadecimal** with no prefix.
- Each pad field is 8 characters corresponding to bits `0..=7`: `R` (Right), `L` (Left), `U` (Up),
  `D` (Down), `A`, `B`, `S` (Select), `T` (Start). Pressed buttons show their glyph; released
  buttons show `.`.
- When any extra port (P2–P4, used for SGB multiplayer) has non-zero input on a frame, all four
  pad columns are written.

### `[events]`, `[chapters]`, `[subtitles]`, `[hashes]`, `[lag]`

All optional sections are written only when non-empty:

```
[events]
F<FRAMEHEX> RESET
F<FRAMEHEX> POWER
F<FRAMEHEX> PERIPHERAL <HEXBYTES>

[chapters]
F<FRAMEHEX> <chapter title>

[subtitles]
F<STARTHEX>-F<ENDHEX> <subtitle text>

[hashes]
F<FRAMEHEX> <16-HEX-DIGIT-STATE-HASH>

[lag]
F<FRAMEHEX>
```

### Minimal example

```
ACGB_TEXT
[format] 3
[emulator] AccuGB 1.0.1
[romCrc32] 1A2B3C4D
[romSize] 32768
[rerecords] 2
[author] an author
[console] 1
[revision] 1
[bootMode] 0
[enableIntro] 0
[rtcMode] 0
[rtcSeed] 0
[allowOpposites] 1
[mouseTilt] 1
[sgbBorder] 1
[disableSgbColors] 0
[totalFrames] 32
[frames]
|0|....A...|
|5|R.......|
|1F|R...A..T|
[events]
F10 RESET
[chapters]
F0 start
[subtitles]
F0-F1F RUN!
```

---

## Binary format (`.acgbin`)

Little-endian scalars. Strings are `u32 length` followed by raw UTF-8 bytes. Arrays are prefixed by
a `u32` element count.

### Layout

```
offset  type      field
------  ----      -----
0       [4]       magic "ACGB"
4       u32       format version (3)
8       u32       rom_crc32
12      u32       rom_size
16      str       emu_version
        u64       rerecords
        str       author
        u8        console_kind
        u8        revision
        u8        boot_mode
        u8        enable_intro (0 or 1)
        u8        rtc_mode
        u64       rtc_seed
        u8        allow_opposites (0 or 1)
        u8        mouse_tilt (0 or 1)
        u8        sgb_border (0 or 1)
        u8        disable_sgb_colors (0 or 1)
        u32       segments.len()
        repeat:   u8 tag + payload (see below)
        u32       hashes.len()
        repeat:   u64 frame, u64 hash
        u32       lag_frames.len()
        repeat:   u64 frame
        u32       extra_inputs.len()
        repeat:   u64 frame, [u8; 3] (P2, P3, P4)
        u32       subtitles.len()
        repeat:   u64 start, u64 end, str text
```

### Segment tags

| Tag | Payload | Meaning |
|-----|---------|---------|
| `0` | `u32 len`, `len` bytes | P1 input bytes (1 byte per frame, LSB = `R,L,U,D,A,B,S,T`). |
| `1` | *(none)* | Soft reset event at the current frame. |
| `2` | *(none)* | Power cycle event at the current frame. |
| `3` | `str title` | Chapter marker at the current frame. |
| `4` | `u32 len`, `len` bytes | Peripheral payload event at the current frame. |

---

## Embedded movie savestates (`AGSM`)

Saved slot files wrap the internal emulator snapshot and optional serialized movie bytes in an
`AGSM` envelope so loading a state recovers the matching movie timeline (bulletproof recording):

```
offset  type      field
------  ----      -----
0       [4]       magic "AGSM"
4       u32       state_len
8       [state]   raw internal snapshot bytes
8+n     u32       movie_len (0 if no movie was active)
12+n    [movie]   serialized `.acgbin` movie bytes (when movie_len > 0)
```

Files without the `AGSM` prefix are treated as raw snapshots with no embedded movie.

---

## TAS sidecar formats

### Branches (`.branches`, `AGBR`)

Saved beside the ROM (or inside `savestates_directory`):

```
[4] magic "AGBR"
u32 version (1)
u64 next_branch_id
u64 active_branch (0 = none, else id + 1)
u32 count
repeat:
  u64 id
  u64 parent (0 = root, else parent_id + 1)
  u64 frame
  u64 rerecords
  str name
  u32 snapshot_len, [snapshot bytes]
  u32 movie_len, [`.acgbin` bytes]
```

### Macros (`tas_macros.txt`)

Stored beside `accugb.cfg`. One tab-separated macro per line:

```
<name>\t<step1>, <step2>, ...
```

Each step is `.` (no input) or `+`-joined button names (`R`/`L`/`U`/`D`/`A`/`B`/`S`/`T`).

### RAM Watch (`.wch`)

Tab-separated lines (blank lines and `#` comments ignored):

```
<ADDRHEX>\t<size: 1|2|4>\t<fmt: u|s|h>\t<name>[\tpin]
SEP\t<label>
```

The optional 5th column (`pin` or `1`) pins the entry to the on-screen Live Watch HUD overlay.

---

## Built-in scripting API

Accessible from **TOOLS → Debug → Lua Script** (supports a Lua subset with variables,
`if`/`elseif`/`else`, `while`, `for`, functions, and an optional `on_frame()` callback):

- `emu.framecount()` — current movie frame
- `emu.lagcount()` — current lag frame count
- `emu.yield()` / `emu.frameadvance()` — stops execution for the current frame
- `memory.readbyte(addr)` / `memory.read_u8(addr)`
- `memory.readbyterange(addr, len)` — returns a 1-indexed table of bytes
- `memory.readword(addr)` / `memory.read_u16(addr)`
- `memory.writebyte(addr, val)` / `memory.write_u8(addr, val)`
- `savestate.save(slot)` / `savestate.load(slot)` — queues save/load for slot `0..=9` (run via frame advance / `debug_step_frame`)
- `joypad.get()` — returns P1 button table (`Right`, `Left`, `Up`, `Down`, `A`, `B`, `Select`, `Start`)
- `joypad.set(tbl)` — overrides P1 input for the frame (and updates the recorded movie frame when recording)
- `gui.text(x, y, text)` / `gui.rect(x, y, w, h)` / `gui.line(x1, y1, x2, y2)` / `gui.pixel(x, y)` — draws overlays scaled onto the emulator screen
- `print(...)` — writes to the script output log

If `on_frame()` is defined, top-level statements execute once on start so script variables persist
across frames; otherwise top-level statements run each frame.
