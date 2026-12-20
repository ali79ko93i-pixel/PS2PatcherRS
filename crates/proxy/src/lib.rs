//! PS2PatcherRS v3.1 — Standalone XInput proxy DLL (`xinput1_3.dll` / `xinput1_4.dll` / `xinput9_1_0.dll`).
//! Features:
//! - Zero background app & zero driver (reads Windows `winmm.dll` directly inside the game).
//! - Exports official XInput API + undocumented ordinals (`@100` `XInputGetStateEx`, `@101..103`).
//! - Hot-reloads `ps2_controller.ini` automatically when modified.
//! - In-game combo: hold Select + L1 (1 sec) to toggle D-Pad <-> Left Stick on the fly.
//! - Optional diagnostic log (`debug_log=1` in `ps2_controller.ini` -> writes `ps2_proxy_log.txt`).

#![allow(non_snake_case, non_camel_case_types)]

use std::ffi::c_void;
use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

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
    curve: f32,
    sensitivity: f32,
    invert_ly: bool,
    invert_ry: bool,
    swap_sticks: bool,
    swap_dpad_left_stick: bool,
    combo_swap_dpad: bool,
    right_axis_mode: u8, // 0=zr, 1=rz, 2=uv
    debug_log: bool,
    btn_map: [u8; 12],
}

impl Default for ProxyConfig {
    fn default() -> Self {
        Self {
            joystick_id: -1,
            xinput_slot: 0,
            deadzone: 0.08,
            curve: 1.0,
            sensitivity: 1.0,
            invert_ly: false,
            invert_ry: false,
            swap_sticks: false,
            swap_dpad_left_stick: false,
            combo_swap_dpad: false,
            right_axis_mode: 0,
            debug_log: false,
            btn_map: [0, 1, 2, 3, 6, 7, 4, 5, 8, 9, 10, 11],
        }
    }
}

struct CachedConfig {
    cfg: ProxyConfig,
    last_check: Instant,
    last_mtime: Option<SystemTime>,
    logged_init: bool,
}

static ENABLED: AtomicBool = AtomicBool::new(true);
static PACKET_COUNTER: AtomicU32 = AtomicU32::new(1);
static RUNTIME_SWAP_DPAD: AtomicBool = AtomicBool::new(false);
static COMBO_HELD: AtomicBool = AtomicBool::new(false);
static MISS_STREAK: AtomicU32 = AtomicU32::new(0);
static STICKY_JOY_ID: AtomicU32 = AtomicU32::new(0xFFFF);
static LAST_GOOD_PAD: Mutex<Option<XINPUT_GAMEPAD>> = Mutex::new(None);
static STATE_CACHE: Mutex<Option<CachedConfig>> = Mutex::new(None);

const DISCONNECT_GRACE_POLLS: u32 = 90;

fn same_pad(a: &XINPUT_GAMEPAD, b: &XINPUT_GAMEPAD) -> bool {
    a.wButtons == b.wButtons
        && a.bLeftTrigger == b.bLeftTrigger
        && a.bRightTrigger == b.bRightTrigger
        && a.sThumbLX == b.sThumbLX
        && a.sThumbLY == b.sThumbLY
        && a.sThumbRX == b.sThumbRX
        && a.sThumbRY == b.sThumbRY
}

#[cfg(windows)]
#[link(name = "winmm")]
extern "system" {
    fn joyGetNumDevs() -> u32;
    fn joyGetPosEx(u_joy_id: u32, pji: *mut JoyInfoEx) -> u32;
}

fn log_line(cfg: &ProxyConfig, msg: &str) {
    if !cfg.debug_log {
        return;
    }
    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(dir) = exe_path.parent() {
            let log_path = dir.join("ps2_proxy_log.txt");
            if let Ok(mut f) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(log_path)
            {
                let _ = writeln!(f, "[PS2PatcherRS v3.1] {}", msg);
            }
        }
    }
}

fn load_config() -> ProxyConfig {
    let Ok(mut guard) = STATE_CACHE.lock() else {
        return ProxyConfig::default();
    };
    let now = Instant::now();
    if let Some(ref mut cached) = *guard {
        if now.duration_since(cached.last_check) < Duration::from_secs(1) {
            return cached.cfg;
        }
        cached.last_check = now;
        if let Ok(exe_path) = std::env::current_exe() {
            if let Some(dir) = exe_path.parent() {
                let ini_path = dir.join("ps2_controller.ini");
                let mtime = std::fs::metadata(&ini_path).and_then(|m| m.modified()).ok();
                if mtime != cached.last_mtime {
                    let mut new_cfg = ProxyConfig::default();
                    if let Ok(content) = std::fs::read_to_string(&ini_path) {
                        parse_ini(&content, &mut new_cfg);
                    }
                    cached.cfg = new_cfg;
                    cached.last_mtime = mtime;
                    RUNTIME_SWAP_DPAD.store(new_cfg.swap_dpad_left_stick, Ordering::Relaxed);
                    log_line(&new_cfg, "Hot-reloaded ps2_controller.ini");
                }
            }
        }
        return cached.cfg;
    }

    let mut cfg = ProxyConfig::default();
    let mut mtime = None;
    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(dir) = exe_path.parent() {
            let ini_path = dir.join("ps2_controller.ini");
            mtime = std::fs::metadata(&ini_path).and_then(|m| m.modified()).ok();
            if let Ok(content) = std::fs::read_to_string(&ini_path) {
                parse_ini(&content, &mut cfg);
            }
        }
    }
    RUNTIME_SWAP_DPAD.store(cfg.swap_dpad_left_stick, Ordering::Relaxed);
    log_line(
        &cfg,
        &format!(
            "Initialized proxy (slot={}, joy_id={}, deadzone={:.2}, curve={:.2})",
            cfg.xinput_slot, cfg.joystick_id, cfg.deadzone, cfg.curve
        ),
    );
    *guard = Some(CachedConfig {
        cfg,
        last_check: now,
        last_mtime: mtime,
        logged_init: true,
    });
    cfg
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
        let as_bool = val == "1" || val.eq_ignore_ascii_case("true");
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
            "curve" => {
                if let Ok(n) = val.parse::<f32>() {
                    cfg.curve = n.clamp(0.5, 3.0);
                }
            }
            "sensitivity" => {
                if let Ok(n) = val.parse::<f32>() {
                    cfg.sensitivity = n.clamp(0.5, 1.5);
                }
            }
            "invert_ly" => cfg.invert_ly = as_bool,
            "invert_ry" => cfg.invert_ry = as_bool,
            "swap_sticks" => cfg.swap_sticks = as_bool,
            "swap_dpad_left_stick" => cfg.swap_dpad_left_stick = as_bool,
            "combo_swap_dpad" => cfg.combo_swap_dpad = as_bool,
            "debug_log" => cfg.debug_log = as_bool,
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

fn apply_curve_deadzone(x: f32, y: f32, deadzone: f32, curve: f32, sensitivity: f32) -> (f32, f32) {
    let mag = (x * x + y * y).sqrt();
    if mag <= deadzone || mag < 1e-6 {
        return (0.0, 0.0);
    }
    let norm_m = ((mag.min(1.0) - deadzone) / (1.0 - deadzone).max(0.01)).clamp(0.0, 1.0);
    let curved = (norm_m.powf(curve.clamp(0.5, 3.0)) * sensitivity).clamp(0.0, 1.0);
    ((x / mag) * curved, (y / mag) * curved)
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
        let sticky = STICKY_JOY_ID.load(Ordering::Relaxed);
        let mut ok = false;
        if sticky < 16 {
            ok = unsafe { joyGetPosEx(sticky, &mut info) == JOYERR_NOERROR };
        }
        if !ok {
            let max = unsafe { joyGetNumDevs() }.min(16);
            for id in 0..max {
                info = JoyInfoEx::default();
                if unsafe { joyGetPosEx(id, &mut info) } == JOYERR_NOERROR {
                    STICKY_JOY_ID.store(id, Ordering::Relaxed);
                    ok = true;
                    break;
                }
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

    // In-game combo toggle: press Select + L1 together once to swap D-Pad <-> Left Stick
    if cfg.combo_swap_dpad {
        let combo = is_down(8) && is_down(4);
        let was = COMBO_HELD.swap(combo, Ordering::Relaxed);
        if combo && !was {
            let prev = RUNTIME_SWAP_DPAD.load(Ordering::Relaxed);
            RUNTIME_SWAP_DPAD.store(!prev, Ordering::Relaxed);
            log_line(cfg, &format!("Combo toggled swap_dpad_left_stick -> {}", !prev));
        }
    }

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

    let (lx, ly) = apply_curve_deadzone(lx, ly, cfg.deadzone, cfg.curve, cfg.sensitivity);
    let (rx, ry) = apply_curve_deadzone(rx, ry, cfg.deadzone, cfg.curve, cfg.sensitivity);

    let pov = info.dw_pov;
    let (mut up, mut down, mut left, mut right) = (false, false, false, false);
    if pov != 0xFFFF && pov < 36000 {
        match ((pov + 2250) / 4500) % 8 {
            0 => up = true,
            1 => { up = true; right = true; }
            2 => right = true,
            3 => { down = true; right = true; }
            4 => down = true,
            5 => { down = true; left = true; }
            6 => left = true,
            7 => { up = true; left = true; }
            _ => {}
        }
    }

    let swap_dpad = RUNTIME_SWAP_DPAD.load(Ordering::Relaxed);
    if swap_dpad {
        let dx = if right { 1.0 } else if left { -1.0 } else { 0.0 };
        let dy = if up { 1.0 } else if down { -1.0 } else { 0.0 };
        pad.sThumbLX = to_i16(dx);
        pad.sThumbLY = to_i16(dy);
        if ly < -0.5 { pad.wButtons |= XINPUT_GAMEPAD_DPAD_UP; }
        if ly > 0.5 { pad.wButtons |= XINPUT_GAMEPAD_DPAD_DOWN; }
        if lx < -0.5 { pad.wButtons |= XINPUT_GAMEPAD_DPAD_LEFT; }
        if lx > 0.5 { pad.wButtons |= XINPUT_GAMEPAD_DPAD_RIGHT; }
    } else {
        if up { pad.wButtons |= XINPUT_GAMEPAD_DPAD_UP; }
        if down { pad.wButtons |= XINPUT_GAMEPAD_DPAD_DOWN; }
        if left { pad.wButtons |= XINPUT_GAMEPAD_DPAD_LEFT; }
        if right { pad.wButtons |= XINPUT_GAMEPAD_DPAD_RIGHT; }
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
        return real_xinput::get_state(dwUserIndex, pState);
    }
    if !ENABLED.load(Ordering::Relaxed) {
        *pState = XINPUT_STATE::default();
        return ERROR_SUCCESS;
    }
    match read_ps2_gamepad(&cfg) {
        Some(pad) => {
            MISS_STREAK.store(0, Ordering::Relaxed);
            let changed = if let Ok(mut last) = LAST_GOOD_PAD.lock() {
                let c = match *last {
                    Some(prev) => !same_pad(&prev, &pad),
                    None => true,
                };
                *last = Some(pad);
                c
            } else {
                true
            };
            let pkt = if changed {
                PACKET_COUNTER.fetch_add(1, Ordering::Relaxed).wrapping_add(1)
            } else {
                PACKET_COUNTER.load(Ordering::Relaxed)
            };
            *pState = XINPUT_STATE {
                dwPacketNumber: pkt,
                Gamepad: pad,
            };
            ERROR_SUCCESS
        }
        None => {
            let misses = MISS_STREAK.fetch_add(1, Ordering::Relaxed).wrapping_add(1);
            if misses <= DISCONNECT_GRACE_POLLS {
                if let Ok(last) = LAST_GOOD_PAD.lock() {
                    if let Some(prev) = *last {
                        *pState = XINPUT_STATE {
                            dwPacketNumber: PACKET_COUNTER.load(Ordering::Relaxed),
                            Gamepad: prev,
                        };
                        return ERROR_SUCCESS;
                    }
                }
            } else if misses == DISCONNECT_GRACE_POLLS + 1 {
                STICKY_JOY_ID.store(0xFFFF, Ordering::Relaxed);
                log_line(&cfg, "PS2 adapter disconnected after grace period");
            }
            real_xinput::get_state(dwUserIndex, pState)
        }
    }
}

#[no_mangle]
pub unsafe extern "system" fn XInputGetStateEx(
    dwUserIndex: u32,
    pState: *mut XINPUT_STATE,
) -> u32 {
    let cfg = load_config();
    if dwUserIndex == cfg.xinput_slot {
        // Silent hook note when diagnostic logging is on
        if let Ok(g) = STATE_CACHE.lock() {
            if let Some(ref c) = *g {
                if !c.logged_init {
                    log_line(&cfg, "Game called XInputGetStateEx (@100)");
                }
            }
        }
    }
    if dwUserIndex != cfg.xinput_slot {
        return real_xinput::get_state_ex(dwUserIndex, pState);
    }
    XInputGetState(dwUserIndex, pState)
}

#[no_mangle]
pub unsafe extern "system" fn XInputSetState(
    dwUserIndex: u32,
    _pVibration: *const XINPUT_VIBRATION,
) -> u32 {
    let cfg = load_config();
    if dwUserIndex != cfg.xinput_slot {
        return real_xinput::set_state(dwUserIndex, _pVibration);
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
        return real_xinput::get_caps(dwUserIndex, _dwFlags, pCapabilities);
    }
    if read_ps2_gamepad(&cfg).is_none() {
        let misses = MISS_STREAK.load(Ordering::Relaxed);
        let has_prev = LAST_GOOD_PAD.lock().map(|g| g.is_some()).unwrap_or(false);
        if !(has_prev && misses <= DISCONNECT_GRACE_POLLS) {
            return real_xinput::get_caps(dwUserIndex, _dwFlags, pCapabilities);
        }
    }
    *pCapabilities = XINPUT_CAPABILITIES {
        Type: 0x01,
        SubType: 0x01,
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
        return real_xinput::get_batt(dwUserIndex, _devType, pBatteryInformation);
    }
    *pBatteryInformation = XINPUT_BATTERY_INFORMATION {
        BatteryType: 0x01,
        BatteryLevel: 0x03,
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
        return real_xinput::get_key(dwUserIndex, _dwReserved, _pKeystroke);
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

#[no_mangle]
pub unsafe extern "system" fn XInputWaitForGuideButton(
    _dwUserIndex: u32,
    _dwFlag: u32,
    _pUnKnown: *mut c_void,
) -> u32 {
    ERROR_DEVICE_NOT_CONNECTED
}

#[no_mangle]
pub unsafe extern "system" fn XInputCancelGuideButtonWait(_dwUserIndex: u32) -> u32 {
    ERROR_SUCCESS
}

#[no_mangle]
pub unsafe extern "system" fn XInputPowerOffController(_dwUserIndex: u32) -> u32 {
    ERROR_SUCCESS
}

// ---------------------------------------------------------------------------
// Real Windows System32 XInput Passthrough (for co-op P2-P4 controllers)
// ---------------------------------------------------------------------------

#[cfg(windows)]
mod real_xinput {
    use super::*;
    use std::ffi::c_char;

    #[link(name = "kernel32")]
    extern "system" {
        fn LoadLibraryA(lp_lib_file_name: *const c_char) -> *mut c_void;
        fn GetProcAddress(h_module: *mut c_void, lp_proc_name: *const c_char) -> *mut c_void;
    }

    type FnGetState = unsafe extern "system" fn(u32, *mut XINPUT_STATE) -> u32;
    type FnSetState = unsafe extern "system" fn(u32, *const XINPUT_VIBRATION) -> u32;
    type FnGetCaps = unsafe extern "system" fn(u32, u32, *mut XINPUT_CAPABILITIES) -> u32;
    type FnGetBatt = unsafe extern "system" fn(u32, u8, *mut XINPUT_BATTERY_INFORMATION) -> u32;
    type FnGetKey = unsafe extern "system" fn(u32, u32, *mut XINPUT_KEYSTROKE) -> u32;

    struct Procs {
        get_state: Option<FnGetState>,
        get_state_ex: Option<FnGetState>,
        set_state: Option<FnSetState>,
        get_caps: Option<FnGetCaps>,
        get_batt: Option<FnGetBatt>,
        get_key: Option<FnGetKey>,
    }

    unsafe impl Send for Procs {}
    unsafe impl Sync for Procs {}

    static REAL: Mutex<Option<Procs>> = Mutex::new(None);

    fn ensure_loaded() -> Option<(
        Option<FnGetState>,
        Option<FnGetState>,
        Option<FnSetState>,
        Option<FnGetCaps>,
        Option<FnGetBatt>,
        Option<FnGetKey>,
    )> {
        let mut g = REAL.lock().ok()?;
        if let Some(ref p) = *g {
            return Some((p.get_state, p.get_state_ex, p.set_state, p.get_caps, p.get_batt, p.get_key));
        }
        let candidates = [
            b"C:\\Windows\\System32\\xinput1_4.dll\0".as_slice(),
            b"C:\\Windows\\System32\\xinput1_3.dll\0".as_slice(),
            b"C:\\Windows\\System32\\xinput9_1_0.dll\0".as_slice(),
        ];
        let mut h: *mut c_void = std::ptr::null_mut();
        for c in candidates {
            let m = unsafe { LoadLibraryA(c.as_ptr() as *const c_char) };
            if !m.is_null() {
                h = m;
                break;
            }
        }
        let procs = if h.is_null() {
            Procs {
                get_state: None,
                get_state_ex: None,
                set_state: None,
                get_caps: None,
                get_batt: None,
                get_key: None,
            }
        } else {
            unsafe {
                let gs = GetProcAddress(h, b"XInputGetState\0".as_ptr() as *const c_char);
                let gse = GetProcAddress(h, 100usize as *const c_char);
                let ss = GetProcAddress(h, b"XInputSetState\0".as_ptr() as *const c_char);
                let gc = GetProcAddress(h, b"XInputGetCapabilities\0".as_ptr() as *const c_char);
                let gb = GetProcAddress(h, b"XInputGetBatteryInformation\0".as_ptr() as *const c_char);
                let gk = GetProcAddress(h, b"XInputGetKeystroke\0".as_ptr() as *const c_char);
                Procs {
                    get_state: if gs.is_null() { None } else { Some(std::mem::transmute(gs)) },
                    get_state_ex: if gse.is_null() { None } else { Some(std::mem::transmute(gse)) },
                    set_state: if ss.is_null() { None } else { Some(std::mem::transmute(ss)) },
                    get_caps: if gc.is_null() { None } else { Some(std::mem::transmute(gc)) },
                    get_batt: if gb.is_null() { None } else { Some(std::mem::transmute(gb)) },
                    get_key: if gk.is_null() { None } else { Some(std::mem::transmute(gk)) },
                }
            }
        };
        let tuple = (procs.get_state, procs.get_state_ex, procs.set_state, procs.get_caps, procs.get_batt, procs.get_key);
        *g = Some(procs);
        Some(tuple)
    }

    pub unsafe fn get_state(idx: u32, p: *mut XINPUT_STATE) -> u32 {
        if let Some((Some(f), _, _, _, _, _)) = ensure_loaded() {
            return f(idx, p);
        }
        ERROR_DEVICE_NOT_CONNECTED
    }

    pub unsafe fn get_state_ex(idx: u32, p: *mut XINPUT_STATE) -> u32 {
        if let Some((gs, gse, _, _, _, _)) = ensure_loaded() {
            if let Some(f) = gse.or(gs) {
                return f(idx, p);
            }
        }
        ERROR_DEVICE_NOT_CONNECTED
    }

    pub unsafe fn set_state(idx: u32, p: *const XINPUT_VIBRATION) -> u32 {
        if let Some((_, _, Some(f), _, _, _)) = ensure_loaded() {
            return f(idx, p);
        }
        ERROR_DEVICE_NOT_CONNECTED
    }

    pub unsafe fn get_caps(idx: u32, flags: u32, p: *mut XINPUT_CAPABILITIES) -> u32 {
        if let Some((_, _, _, Some(f), _, _)) = ensure_loaded() {
            return f(idx, flags, p);
        }
        ERROR_DEVICE_NOT_CONNECTED
    }

    pub unsafe fn get_batt(idx: u32, dev: u8, p: *mut XINPUT_BATTERY_INFORMATION) -> u32 {
        if let Some((_, _, _, _, Some(f), _)) = ensure_loaded() {
            return f(idx, dev, p);
        }
        ERROR_DEVICE_NOT_CONNECTED
    }

    pub unsafe fn get_key(idx: u32, res: u32, p: *mut XINPUT_KEYSTROKE) -> u32 {
        if let Some((_, _, _, _, _, Some(f))) = ensure_loaded() {
            return f(idx, res, p);
        }
        ERROR_DEVICE_NOT_CONNECTED
    }
}

#[cfg(not(windows))]
mod real_xinput {
    use super::*;
    pub unsafe fn get_state(_idx: u32, _p: *mut XINPUT_STATE) -> u32 { ERROR_DEVICE_NOT_CONNECTED }
    pub unsafe fn get_state_ex(_idx: u32, _p: *mut XINPUT_STATE) -> u32 { ERROR_DEVICE_NOT_CONNECTED }
    pub unsafe fn set_state(_idx: u32, _p: *const XINPUT_VIBRATION) -> u32 { ERROR_DEVICE_NOT_CONNECTED }
    pub unsafe fn get_caps(_idx: u32, _flags: u32, _p: *mut XINPUT_CAPABILITIES) -> u32 { ERROR_DEVICE_NOT_CONNECTED }
    pub unsafe fn get_batt(_idx: u32, _dev: u8, _p: *mut XINPUT_BATTERY_INFORMATION) -> u32 { ERROR_DEVICE_NOT_CONNECTED }
    pub unsafe fn get_key(_idx: u32, _res: u32, _p: *mut XINPUT_KEYSTROKE) -> u32 { ERROR_DEVICE_NOT_CONNECTED }
}
