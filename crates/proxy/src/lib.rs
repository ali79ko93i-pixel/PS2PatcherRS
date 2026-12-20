//! Standalone zero-dependency XInput proxy DLL (`xinput1_3.dll` / `xinput1_4.dll` / `xinput9_1_0.dll`).
//! Drop next to a Windows game `.exe` (with optional `ps2_controller.ini`) so the game natively
//! reads a connected PS2 USB controller via Windows `winmm.dll` — no background app or driver needed.

#![allow(non_snake_case, non_camel_case_types)]

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Mutex;

const ERROR_SUCCESS: u32 = 0;
const ERROR_DEVICE_NOT_CONNECTED: u32 = 1167;
const ERROR_EMPTY: u32 = 4306;

const JOY_RETURNALL: u32 = 0x0000_00FF;
const JOYERR_NOERROR: u32 = 0;

// XInput buttons
const XINPUT_GAMEPAD_DPAD_UP: u16 = 0x0001;
const XINPUT_GAMEPAD_DPAD_DOWN: u16 = 0x0002;
const XINPUT_GAMEPAD_DPAD_LEFT: u16 = 0x0004;
const XINPUT_GAMEPAD_DPAD_RIGHT: u16 = 0x0008;
const XINPUT_GAMEPAD_START: u16 = 0x0010;
const XINPUT_GAMEPAD_BACK: u16 = 0x0020;
const XINPUT_GAMEPAD_LEFT_THUMB: u16 = 0x0040;
const XINPUT_GAMEPAD_RIGHT_THUMB: u16 = 0x0080;
const XINPUT_GAMEPAD_LEFT_SHOULDER: u16 = 0x0100;
const XINPUT_GAMEPAD_RIGHT_SHOULDER: u16 = 0x0200;
const XINPUT_GAMEPAD_A: u16 = 0x1000;
const XINPUT_GAMEPAD_B: u16 = 0x2000;
const XINPUT_GAMEPAD_X: u16 = 0x4000;
const XINPUT_GAMEPAD_Y: u16 = 0x8000;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct XINPUT_GAMEPAD {
    pub wButtons: u16,
    pub bLeftTrigger: u8,
    pub bRightTrigger: u8,
    pub sThumbLX: i16,
    pub sThumbLY: i16,
    pub sThumbRX: i16,
    pub sThumbRY: i16,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct XINPUT_STATE {
    pub dwPacketNumber: u32,
    pub Gamepad: XINPUT_GAMEPAD,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct XINPUT_VIBRATION {
    pub wLeftMotorSpeed: u16,
    pub wRightMotorSpeed: u16,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct XINPUT_CAPABILITIES {
    pub Type: u8,
    pub SubType: u8,
    pub Flags: u16,
    pub Gamepad: XINPUT_GAMEPAD,
    pub Vibration: XINPUT_VIBRATION,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct XINPUT_BATTERY_INFORMATION {
    pub BatteryType: u8,
    pub BatteryLevel: u8,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct XINPUT_KEYSTROKE {
    pub VirtualKey: u16,
    pub Unicode: u16,
    pub Flags: u16,
    pub UserIndex: u8,
    pub HidCode: u8,
}

#[repr(C)]
struct JoyInfoEx {
    dw_size: u32,
    dw_flags: u32,
    dw_xpos: u32,
    dw_ypos: u32,
    dw_zpos: u32,
    dw_rpos: u32,
    dw_upos: u32,
    dw_vpos: u32,
    dw_buttons: u32,
    dw_button_number: u32,
    dw_pov: u32,
    dw_reserved1: u32,
    dw_reserved2: u32,
}

impl Default for JoyInfoEx {
    fn default() -> Self {
        Self {
            dw_size: std::mem::size_of::<JoyInfoEx>() as u32,
            dw_flags: JOY_RETURNALL,
            dw_xpos: 32767,
            dw_ypos: 32767,
            dw_zpos: 32767,
            dw_rpos: 32767,
            dw_upos: 32767,
            dw_vpos: 32767,
            dw_buttons: 0,
            dw_button_number: 0,
            dw_pov: 0xFFFF,
            dw_reserved1: 0,
            dw_reserved2: 0,
        }
    }
}

#[derive(Clone, Copy)]
struct ProxyConfig {
    joystick_id: i32,
    xinput_slot: u32,
    deadzone: f32,
    sensitivity: f32,
    invert_ly: bool,
    invert_ry: bool,
    swap_sticks: bool,
    swap_dpad_left_stick: bool,
    right_axis_mode: u8, // 0=zr, 1=rz, 2=uv
    // 0=tri,1=cir,2=cro,3=squ,4=l1,5=r1,6=l2,7=r2,8=sel,9=str,10=l3,11=r3
    btn_map: [u8; 12],
}

impl Default for ProxyConfig {
    fn default() -> Self {
        Self {
            joystick_id: -1,
            xinput_slot: 0,
            deadzone: 0.08,
            sensitivity: 1.0,
            invert_ly: false,
            invert_ry: false,
            swap_sticks: false,
            swap_dpad_left_stick: false,
            right_axis_mode: 0,
            btn_map: [0, 1, 2, 3, 6, 7, 4, 5, 8, 9, 10, 11],
        }
    }
}

static ENABLED: AtomicBool = AtomicBool::new(true);
static PACKET_COUNTER: AtomicU32 = AtomicU32::new(1);
static LAST_BUTTONS: AtomicU32 = AtomicU32::new(0);
static CONFIG: Mutex<Option<ProxyConfig>> = Mutex::new(None);

#[cfg(windows)]
#[link(name = "winmm")]
extern "system" {
    fn joyGetNumDevs() -> u32;
    fn joyGetPosEx(u_joy_id: u32, pji: *mut JoyInfoEx) -> u32;
}

fn load_config() -> ProxyConfig {
    if let Ok(mut guard) = CONFIG.lock() {
        if let Some(cfg) = *guard {
            return cfg;
        }
        let mut cfg = ProxyConfig::default();
        if let Ok(exe_path) = std::env::current_exe() {
            if let Some(dir) = exe_path.parent() {
                let ini_path = dir.join("ps2_controller.ini");
                if let Ok(content) = std::fs::read_to_string(&ini_path) {
                    parse_ini(&content, &mut cfg);
                }
            }
        }
        *guard = Some(cfg);
        return cfg;
    }
    ProxyConfig::default()
}

fn parse_ini(text: &str, cfg: &mut ProxyConfig) {
    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let key = k.trim().to_ascii_lowercase();
        let val = v.trim();
        match key.as_str() {
            "joystick_id" => {
                if let Ok(n) = val.parse::<i32>() {
                    cfg.joystick_id = n;
                }
            }
            "xinput_slot" => {
                if let Ok(n) = val.parse::<u32>() {
                    cfg.xinput_slot = n.min(3);
                }
            }
            "deadzone" => {
                if let Ok(n) = val.parse::<f32>() {
                    cfg.deadzone = n.clamp(0.0, 0.45);
                }
            }
            "sensitivity" => {
                if let Ok(n) = val.parse::<f32>() {
                    cfg.sensitivity = n.clamp(0.5, 1.5);
                }
            }
            "invert_ly" => cfg.invert_ly = val == "1" || val.eq_ignore_ascii_case("true"),
            "invert_ry" => cfg.invert_ry = val == "1" || val.eq_ignore_ascii_case("true"),
            "swap_sticks" => cfg.swap_sticks = val == "1" || val.eq_ignore_ascii_case("true"),
            "swap_dpad_left_stick" => {
                cfg.swap_dpad_left_stick = val == "1" || val.eq_ignore_ascii_case("true")
            }
            "right_axis" => {
                cfg.right_axis_mode = match val.to_ascii_lowercase().as_str() {
                    "rz" => 1,
                    "uv" => 2,
                    _ => 0,
                };
            }
            "triangle" => assign_btn(&mut cfg.btn_map[0], val),
            "circle" => assign_btn(&mut cfg.btn_map[1], val),
            "cross" => assign_btn(&mut cfg.btn_map[2], val),
            "square" => assign_btn(&mut cfg.btn_map[3], val),
            "l1" => assign_btn(&mut cfg.btn_map[4], val),
            "r1" => assign_btn(&mut cfg.btn_map[5], val),
            "l2" => assign_btn(&mut cfg.btn_map[6], val),
            "r2" => assign_btn(&mut cfg.btn_map[7], val),
            "select" => assign_btn(&mut cfg.btn_map[8], val),
            "start" => assign_btn(&mut cfg.btn_map[9], val),
            "l3" => assign_btn(&mut cfg.btn_map[10], val),
            "r3" => assign_btn(&mut cfg.btn_map[11], val),
            _ => {}
        }
    }
}

fn assign_btn(slot: &mut u8, val: &str) {
    if let Ok(n) = val.parse::<u8>() {
        if n < 32 {
            *slot = n;
        }
    }
}

fn norm_axis(val: u32) -> f32 {
    ((val as f32 / 65535.0) * 2.0 - 1.0).clamp(-1.0, 1.0)
}

fn apply_deadzone(x: f32, y: f32, deadzone: f32, sensitivity: f32) -> (f32, f32) {
    let mag = (x * x + y * y).sqrt();
    if mag <= deadzone || mag < 1e-6 {
        return (0.0, 0.0);
    }
    let scaled = (((mag.min(1.0) - deadzone) / (1.0 - deadzone).max(0.01)) * sensitivity)
        .clamp(0.0, 1.0);
    ((x / mag) * scaled, (y / mag) * scaled)
}

fn to_i16(v: f32) -> i16 {
    let c = v.clamp(-1.0, 1.0);
    if c >= 0.0 {
        (c * 32767.0).round() as i16
    } else {
        (c * 32768.0).round() as i16
    }
}

#[cfg(windows)]
fn read_ps2_gamepad(cfg: &ProxyConfig) -> Option<XINPUT_GAMEPAD> {
    let mut info = JoyInfoEx::default();
    let found = if cfg.joystick_id >= 0 {
        unsafe { joyGetPosEx(cfg.joystick_id as u32, &mut info) == JOYERR_NOERROR }
    } else {
        let max = unsafe { joyGetNumDevs() }.min(16);
        let mut ok = false;
        for id in 0..max {
            info = JoyInfoEx::default();
            if unsafe { joyGetPosEx(id, &mut info) } == JOYERR_NOERROR {
                ok = true;
                break;
            }
        }
        ok
    };
    if !found {
        return None;
    }

    let mut pad = XINPUT_GAMEPAD::default();
    let hw = info.dw_buttons;
    let is_down = |idx: usize| -> bool {
        let b = cfg.btn_map[idx] as u32;
        b < 32 && (hw & (1u32 << b)) != 0
    };

    if is_down(0) {
        pad.wButtons |= XINPUT_GAMEPAD_Y; // Triangle
    }
    if is_down(1) {
        pad.wButtons |= XINPUT_GAMEPAD_B; // Circle
    }
    if is_down(2) {
        pad.wButtons |= XINPUT_GAMEPAD_A; // Cross
    }
    if is_down(3) {
        pad.wButtons |= XINPUT_GAMEPAD_X; // Square
    }
    if is_down(4) {
        pad.wButtons |= XINPUT_GAMEPAD_LEFT_SHOULDER; // L1
    }
    if is_down(5) {
        pad.wButtons |= XINPUT_GAMEPAD_RIGHT_SHOULDER; // R1
    }
    if is_down(6) {
        pad.bLeftTrigger = 255; // L2
    }
    if is_down(7) {
        pad.bRightTrigger = 255; // R2
    }
    if is_down(8) {
        pad.wButtons |= XINPUT_GAMEPAD_BACK; // Select
    }
    if is_down(9) {
        pad.wButtons |= XINPUT_GAMEPAD_START; // Start
    }
    if is_down(10) {
        pad.wButtons |= XINPUT_GAMEPAD_LEFT_THUMB; // L3
    }
    if is_down(11) {
        pad.wButtons |= XINPUT_GAMEPAD_RIGHT_THUMB; // R3
    }

    let mut lx = norm_axis(info.dw_xpos);
    let mut ly = norm_axis(info.dw_ypos);
    let (mut rx, mut ry) = match cfg.right_axis_mode {
        1 => (norm_axis(info.dw_rpos), norm_axis(info.dw_zpos)),
        2 => (norm_axis(info.dw_upos), norm_axis(info.dw_vpos)),
        _ => (norm_axis(info.dw_zpos), norm_axis(info.dw_rpos)),
    };

    if cfg.swap_sticks {
        std::mem::swap(&mut lx, &mut rx);
        std::mem::swap(&mut ly, &mut ry);
    }
    if cfg.invert_ly {
        ly = -ly;
    }
    if cfg.invert_ry {
        ry = -ry;
    }

    let (lx, ly) = apply_deadzone(lx, ly, cfg.deadzone, cfg.sensitivity);
    let (rx, ry) = apply_deadzone(rx, ry, cfg.deadzone, cfg.sensitivity);

    let pov = info.dw_pov;
    let (mut up, mut down, mut left, mut right) = (false, false, false, false);
    if pov != 0xFFFF && pov < 36000 {
        match ((pov + 2250) / 4500) % 8 {
            0 => up = true,
            1 => {
                up = true;
                right = true;
            }
            2 => right = true,
            3 => {
                down = true;
                right = true;
            }
            4 => down = true,
            5 => {
                down = true;
                left = true;
            }
            6 => left = true,
            7 => {
                up = true;
                left = true;
            }
            _ => {}
        }
    }

    if cfg.swap_dpad_left_stick {
        let dx = if right {
            1.0
        } else if left {
            -1.0
        } else {
            0.0
        };
        let dy = if up {
            1.0
        } else if down {
            -1.0
        } else {
            0.0
        };
        pad.sThumbLX = to_i16(dx);
        pad.sThumbLY = to_i16(dy);
        if ly < -0.5 {
            pad.wButtons |= XINPUT_GAMEPAD_DPAD_UP;
        }
        if ly > 0.5 {
            pad.wButtons |= XINPUT_GAMEPAD_DPAD_DOWN;
        }
        if lx < -0.5 {
            pad.wButtons |= XINPUT_GAMEPAD_DPAD_LEFT;
        }
        if lx > 0.5 {
            pad.wButtons |= XINPUT_GAMEPAD_DPAD_RIGHT;
        }
    } else {
        if up {
            pad.wButtons |= XINPUT_GAMEPAD_DPAD_UP;
        }
        if down {
            pad.wButtons |= XINPUT_GAMEPAD_DPAD_DOWN;
        }
        if left {
            pad.wButtons |= XINPUT_GAMEPAD_DPAD_LEFT;
        }
        if right {
            pad.wButtons |= XINPUT_GAMEPAD_DPAD_RIGHT;
        }
        // XInput Y axis is positive UP; winmm Y axis is positive DOWN.
        pad.sThumbLX = to_i16(lx);
        pad.sThumbLY = to_i16(-ly);
    }

    pad.sThumbRX = to_i16(rx);
    pad.sThumbRY = to_i16(-ry);
    Some(pad)
}

#[cfg(not(windows))]
fn read_ps2_gamepad(_cfg: &ProxyConfig) -> Option<XINPUT_GAMEPAD> {
    None
}

#[no_mangle]
pub unsafe extern "system" fn XInputGetState(
    dwUserIndex: u32,
    pState: *mut XINPUT_STATE,
) -> u32 {
    if pState.is_null() {
        return ERROR_DEVICE_NOT_CONNECTED;
    }
    let cfg = load_config();
    if dwUserIndex != cfg.xinput_slot {
        return ERROR_DEVICE_NOT_CONNECTED;
    }
    if !ENABLED.load(Ordering::Relaxed) {
        *pState = XINPUT_STATE::default();
        return ERROR_SUCCESS;
    }
    let Some(pad) = read_ps2_gamepad(&cfg) else {
        return ERROR_DEVICE_NOT_CONNECTED;
    };
    let prev = LAST_BUTTONS.swap(pad.wButtons as u32, Ordering::Relaxed);
    let pkt = if prev != pad.wButtons as u32 {
        PACKET_COUNTER.fetch_add(1, Ordering::Relaxed).wrapping_add(1)
    } else {
        PACKET_COUNTER.fetch_add(1, Ordering::Relaxed)
    };
    *pState = XINPUT_STATE {
        dwPacketNumber: pkt,
        Gamepad: pad,
    };
    ERROR_SUCCESS
}

#[no_mangle]
pub unsafe extern "system" fn XInputSetState(
    dwUserIndex: u32,
    _pVibration: *const XINPUT_VIBRATION,
) -> u32 {
    let cfg = load_config();
    if dwUserIndex != cfg.xinput_slot {
        return ERROR_DEVICE_NOT_CONNECTED;
    }
    ERROR_SUCCESS
}

#[no_mangle]
pub unsafe extern "system" fn XInputGetCapabilities(
    dwUserIndex: u32,
    _dwFlags: u32,
    pCapabilities: *mut XINPUT_CAPABILITIES,
) -> u32 {
    if pCapabilities.is_null() {
        return ERROR_DEVICE_NOT_CONNECTED;
    }
    let cfg = load_config();
    if dwUserIndex != cfg.xinput_slot {
        return ERROR_DEVICE_NOT_CONNECTED;
    }
    if read_ps2_gamepad(&cfg).is_none() {
        return ERROR_DEVICE_NOT_CONNECTED;
    }
    *pCapabilities = XINPUT_CAPABILITIES {
        Type: 0x01,    // XINPUT_DEVTYPE_GAMEPAD
        SubType: 0x01, // XINPUT_DEVSUBTYPE_GAMEPAD
        Flags: 0,
        Gamepad: XINPUT_GAMEPAD {
            wButtons: 0xF3FF,
            bLeftTrigger: 0xFF,
            bRightTrigger: 0xFF,
            sThumbLX: -64,
            sThumbLY: -64,
            sThumbRX: -64,
            sThumbRY: -64,
        },
        Vibration: XINPUT_VIBRATION::default(),
    };
    ERROR_SUCCESS
}

#[no_mangle]
pub unsafe extern "system" fn XInputEnable(enable: i32) {
    ENABLED.store(enable != 0, Ordering::Relaxed);
}

#[no_mangle]
pub unsafe extern "system" fn XInputGetBatteryInformation(
    dwUserIndex: u32,
    _devType: u8,
    pBatteryInformation: *mut XINPUT_BATTERY_INFORMATION,
) -> u32 {
    if pBatteryInformation.is_null() {
        return ERROR_DEVICE_NOT_CONNECTED;
    }
    let cfg = load_config();
    if dwUserIndex != cfg.xinput_slot {
        return ERROR_DEVICE_NOT_CONNECTED;
    }
    *pBatteryInformation = XINPUT_BATTERY_INFORMATION {
        BatteryType: 0x01,  // WIRED
        BatteryLevel: 0x03, // FULL
    };
    ERROR_SUCCESS
}

#[no_mangle]
pub unsafe extern "system" fn XInputGetKeystroke(
    dwUserIndex: u32,
    _dwReserved: u32,
    _pKeystroke: *mut XINPUT_KEYSTROKE,
) -> u32 {
    let cfg = load_config();
    if dwUserIndex != cfg.xinput_slot {
        return ERROR_DEVICE_NOT_CONNECTED;
    }
    ERROR_EMPTY
}

#[no_mangle]
pub unsafe extern "system" fn XInputGetDSoundAudioDeviceGuids(
    dwUserIndex: u32,
    _pDSoundRenderGuid: *mut c_void,
    _pDSoundCaptureGuid: *mut c_void,
) -> u32 {
    let cfg = load_config();
    if dwUserIndex != cfg.xinput_slot {
        return ERROR_DEVICE_NOT_CONNECTED;
    }
    ERROR_SUCCESS
}
