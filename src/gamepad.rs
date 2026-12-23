// gamepad support!
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[cfg(windows)]
fn xinput_set_vibration(index: u32, left: u16, right: u16) {
    #[repr(C)]
    struct XInputVibration {
        left_motor_speed: u16,
        right_motor_speed: u16,
    }
    type XInputSetStateFn =
        unsafe extern "system" fn(u32, *const XInputVibration) -> u32;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn LoadLibraryW(name: *const u16) -> *mut std::ffi::c_void;
        fn GetProcAddress(
            module: *mut std::ffi::c_void,
            name: *const u8,
        ) -> *mut std::ffi::c_void;
    }
    static SET_STATE: std::sync::OnceLock<Option<usize>> = std::sync::OnceLock::new();
    let addr = *SET_STATE.get_or_init(|| {
        for dll in ["xinput1_4.dll", "xinput1_3.dll", "xinput9_1_0.dll"] {
            let wide: Vec<u16> = dll.encode_utf16().chain(std::iter::once(0)).collect();
            let module = unsafe { LoadLibraryW(wide.as_ptr()) };
            if module.is_null() {
                continue;
            }
            let proc = unsafe { GetProcAddress(module, b"XInputSetState\0".as_ptr()) };
            if !proc.is_null() {
                return Some(proc as usize);
            }
        }
        None
    });
    if let Some(addr) = addr {
        let func: XInputSetStateFn = unsafe { std::mem::transmute(addr) };
        let vibration = XInputVibration {
            left_motor_speed: left,
            right_motor_speed: right,
        };
        unsafe {
            func(index, &vibration);
        }
    }
}

#[cfg(not(windows))]
fn xinput_set_vibration(_index: u32, _left: u16, _right: u16) {}

#[derive(Debug, Clone, Copy)]
pub struct GamepadSlotState {
    pub present: bool,
    pub buttons: [bool; 8],
    pub stick_x: f32,
    pub stick_y: f32,
}

impl Default for GamepadSlotState {
    fn default() -> Self {
        Self {
            present: false,
            buttons: [false; 8],
            stick_x: 0.0,
            stick_y: 0.0,
        }
    }
}

struct RawPad {
    south: bool,
    east: bool,
    start: bool,
    select: bool,
    up: bool,
    down: bool,
    left: bool,
    right: bool,
    stick_x: f32,
    stick_y: f32,
}

pub struct GamepadHub {
    pub state: Arc<Mutex<[GamepadSlotState; 4]>>,
    pub rumble: Arc<Mutex<[bool; 4]>>,
}

// polling and rumble for gamepad!
pub fn spawn_gamepad_thread() -> GamepadHub {
    let shared = Arc::new(Mutex::new([GamepadSlotState::default(); 4]));
    let rumble_shared = Arc::new(Mutex::new([false; 4]));
    let worker = Arc::clone(&shared);
    let rumble_worker = Arc::clone(&rumble_shared);
    std::thread::spawn(move || {
        let gilrs = loop {
            match gilrs::Gilrs::new() {
                Ok(g) => break g,
                Err(_) => std::thread::sleep(Duration::from_secs(1)),
            }
        };
        let mut was_rumbling = [false; 4];
        let mut slot_of: HashMap<gilrs::GamepadId, usize> = HashMap::new();
        let mut raws: [Option<RawPad>; 4] = std::array::from_fn(|_| None);
        loop {
            let mut seen: Vec<gilrs::GamepadId> = Vec::new();
            for (id, pad) in gilrs.gamepads() {
                seen.push(id);
                let slot = match slot_of.get(&id) {
                    Some(&s) => s,
                    None => {
                        let s = (0..4)
                            .find(|&i| raws[i].is_none())
                            .unwrap_or(usize::MAX);
                        if s == usize::MAX {
                            continue;
                        }
                        slot_of.insert(id, s);
                        s
                    }
                };
                raws[slot] = Some(RawPad {
                    south: pad.is_pressed(gilrs::Button::South),
                    east: pad.is_pressed(gilrs::Button::East),
                    start: pad.is_pressed(gilrs::Button::Start),
                    select: pad.is_pressed(gilrs::Button::Select),
                    up: pad.is_pressed(gilrs::Button::DPadUp),
                    down: pad.is_pressed(gilrs::Button::DPadDown),
                    left: pad.is_pressed(gilrs::Button::DPadLeft),
                    right: pad.is_pressed(gilrs::Button::DPadRight),
                    stick_x: pad
                        .axis_data(gilrs::Axis::LeftStickX)
                        .map_or(0.0, |a| a.value()),
                    stick_y: pad
                        .axis_data(gilrs::Axis::LeftStickY)
                        .map_or(0.0, |a| a.value()),
                });
            }
            slot_of.retain(|id, slot| {
                if seen.contains(id) {
                    true
                } else {
                    raws[*slot] = None;
                    false
                }
            });
            let rumble_cmd = rumble_worker.lock().map(|r| *r).unwrap_or([false; 4]);
            for slot in 0..4 {
                if slot_of.values().any(|&s| s == slot) {
                    if rumble_cmd[slot] && !was_rumbling[slot] {
                        xinput_set_vibration(slot as u32, 0xFFFF, 0xFFFF);
                    } else if !rumble_cmd[slot] && was_rumbling[slot] {
                        xinput_set_vibration(slot as u32, 0, 0);
                    }
                    was_rumbling[slot] = rumble_cmd[slot];
                }
            }
            if let Ok(mut out) = worker.lock() {
                for (i, raw) in raws.iter().enumerate() {
                    match raw {
                        Some(r) => {
                            out[i] = GamepadSlotState {
                                present: true,
                                buttons: [
                                    r.right || r.stick_x > 0.5,
                                    r.left || r.stick_x < -0.5,
                                    r.up || r.stick_y > 0.5,
                                    r.down || r.stick_y < -0.5,
                                    r.south,
                                    r.east,
                                    r.select,
                                    r.start,
                                ],
                                stick_x: r.stick_x,
                                stick_y: r.stick_y,
                            };
                        }
                        None => {
                            out[i] = GamepadSlotState::default();
                        }
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(4));
        }
    });
    GamepadHub {
        state: shared,
        rumble: rumble_shared,
    }
}
