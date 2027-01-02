// the different modules that make up this emulator!
pub mod apu;
#[cfg(not(target_arch = "wasm32"))]
pub mod avi;
pub mod bess;
pub mod bootroms;
pub mod bus;
pub mod cartridge;
pub mod cpu;
pub mod disasm;
#[cfg(any(feature = "mobile", feature = "web"))]
pub(crate) mod frontend;
#[cfg(feature = "mobile")]
pub mod ffi;
#[cfg(feature = "desktop")]
pub mod gamepad;
pub mod gba_init_ram;
pub mod gbs;
pub mod joypad;
pub mod movie;
pub mod ppu;
pub mod printer;
pub mod ram_search;
pub mod ram_watch;
#[cfg(all(feature = "ra", not(target_arch = "wasm32")))]
pub mod ra;
pub mod script;
pub mod serial;
#[cfg(feature = "desktop")]
pub mod shader;
pub(crate) mod snapshot;
pub mod intro;
pub mod sgb;
pub mod sym;
pub(crate) mod time;
pub mod timer;
pub mod video;
#[cfg(not(target_arch = "wasm32"))]
pub mod wav;
#[cfg(all(target_arch = "wasm32", feature = "web"))]
pub mod wasm;
pub mod workboy;
