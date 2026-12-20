use anyhow::{anyhow, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

pub const BACKUP_DIR_NAME: &str = "_ps2patcher_backup";
pub const CONFIG_FILE_NAME: &str = "ps2_controller.ini";
pub const MANIFEST_FILE_NAME: &str = "manifest.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Arch {
    X86,
    X64,
    Unknown,
}

impl Arch {
    pub fn label(self) -> &'static str {
        match self {
            Arch::X86 => "32-bit (x86)",
            Arch::X64 => "64-bit (x64)",
            Arch::Unknown => "غير معروف",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Ps2Button {
    Triangle,
    Circle,
    Cross,
    Square,
    L1,
    R1,
    L2,
    R2,
    Select,
    Start,
    L3,
    R3,
}

impl Ps2Button {
    pub const ALL: [Ps2Button; 12] = [
        Ps2Button::Triangle,
        Ps2Button::Circle,
        Ps2Button::Cross,
        Ps2Button::Square,
        Ps2Button::L1,
        Ps2Button::R1,
        Ps2Button::L2,
        Ps2Button::R2,
        Ps2Button::Select,
        Ps2Button::Start,
        Ps2Button::L3,
        Ps2Button::R3,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Ps2Button::Triangle => "Triangle △",
            Ps2Button::Circle => "Circle ○",
            Ps2Button::Cross => "Cross ×",
            Ps2Button::Square => "Square □",
            Ps2Button::L1 => "L1",
            Ps2Button::R1 => "R1",
            Ps2Button::L2 => "L2",
            Ps2Button::R2 => "R2",
            Ps2Button::Select => "Select",
            Ps2Button::Start => "Start",
            Ps2Button::L3 => "L3",
            Ps2Button::R3 => "R3",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Ps2Button::Triangle => "triangle",
            Ps2Button::Circle => "circle",
            Ps2Button::Cross => "cross",
            Ps2Button::Square => "square",
            Ps2Button::L1 => "l1",
            Ps2Button::R1 => "r1",
            Ps2Button::L2 => "l2",
            Ps2Button::R2 => "r2",
            Ps2Button::Select => "select",
            Ps2Button::Start => "start",
            Ps2Button::L3 => "l3",
            Ps2Button::R3 => "r3",
        }
    }

    pub fn index(self) -> usize {
        match self {
            Ps2Button::Triangle => 0,
            Ps2Button::Circle => 1,
            Ps2Button::Cross => 2,
            Ps2Button::Square => 3,
            Ps2Button::L1 => 4,
            Ps2Button::R1 => 5,
            Ps2Button::L2 => 6,
            Ps2Button::R2 => 7,
            Ps2Button::Select => 8,
            Ps2Button::Start => 9,
            Ps2Button::L3 => 10,
            Ps2Button::R3 => 11,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum RightAxisLayout {
    #[default]
    ZAndR,
    RAndZ,
    UAndV,
}

impl RightAxisLayout {
    pub fn as_str(self) -> &'static str {
        match self {
            RightAxisLayout::ZAndR => "zr",
            RightAxisLayout::RAndZ => "rz",
            RightAxisLayout::UAndV => "uv",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            RightAxisLayout::ZAndR => "Z / R (الأكثر شيوعاً)",
            RightAxisLayout::RAndZ => "R / Z (معكوس)",
            RightAxisLayout::UAndV => "U / V (محولات بديلة)",
        }
    }
}

/// Configuration written to `ps2_controller.ini` right next to the game's `.exe`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ps2IniConfig {
    /// -1 = auto-detect first connected joystick, or 0..15 explicit winmm slot
    pub joystick_id: i32,
    /// Target XInput player slot (0..3)
    pub xinput_slot: u32,
    /// 0-based hardware button index for each Ps2Button::ALL
    pub button_map: [u8; 12],
    pub deadzone: f32,
    pub curve: f32,
    pub sensitivity: f32,
    pub invert_ly: bool,
    pub invert_ry: bool,
    pub swap_sticks: bool,
    pub swap_dpad_left_stick: bool,
    pub combo_swap_dpad: bool,
    pub debug_log: bool,
    pub right_axis: RightAxisLayout,
}

impl Default for Ps2IniConfig {
    fn default() -> Self {
        Self {
            joystick_id: -1,
            xinput_slot: 0,
            // Common Twin USB / PS2 adapter layout
            button_map: [0, 1, 2, 3, 6, 7, 4, 5, 8, 9, 10, 11],
            deadzone: 0.08,
            curve: 1.0,
            sensitivity: 1.0,
            invert_ly: false,
            invert_ry: false,
            swap_sticks: false,
            swap_dpad_left_stick: false,
            combo_swap_dpad: false,
            debug_log: false,
            right_axis: RightAxisLayout::ZAndR,
        }
    }
}

impl Ps2IniConfig {
    pub fn to_ini_string(&self) -> String {
        let mut s = String::new();
        s.push_str("# PS2PatcherRS v2.0 - إعدادات يد PS2 لهذه اللعبة (يدعم التحديث الفوري)\n");
        s.push_str(&format!("joystick_id={}\n", self.joystick_id));
        s.push_str(&format!("xinput_slot={}\n", self.xinput_slot));
        s.push_str(&format!("deadzone={:.3}\n", self.deadzone.clamp(0.0, 0.45)));
        s.push_str(&format!("curve={:.3}\n", self.curve.clamp(0.5, 3.0)));
        s.push_str(&format!(
            "sensitivity={:.3}\n",
            self.sensitivity.clamp(0.5, 1.5)
        ));
        s.push_str(&format!(
            "combo_swap_dpad={}\n",
            if self.combo_swap_dpad { 1 } else { 0 }
        ));
        s.push_str(&format!(
            "debug_log={}\n",
            if self.debug_log { 1 } else { 0 }
        ));
        s.push_str(&format!("invert_ly={}\n", if self.invert_ly { 1 } else { 0 }));
        s.push_str(&format!("invert_ry={}\n", if self.invert_ry { 1 } else { 0 }));
        s.push_str(&format!(
            "swap_sticks={}\n",
            if self.swap_sticks { 1 } else { 0 }
        ));
        s.push_str(&format!(
            "swap_dpad_left_stick={}\n",
            if self.swap_dpad_left_stick { 1 } else { 0 }
        ));
        s.push_str(&format!("right_axis={}\n", self.right_axis.as_str()));
        s.push_str("\n# أرقام الأزرار (0-based hardware button index)\n");
        for btn in Ps2Button::ALL {
            s.push_str(&format!("{}={}\n", btn.key(), self.button_map[btn.index()]));
        }
        s
    }
}

#[derive(Debug, Clone)]
pub struct ExeInfo {
    pub path: PathBuf,
    pub rel_name: String,
    pub arch: Arch,
    pub xinput_imports: Vec<String>,
    pub size_bytes: u64,
}

#[derive(Debug, Clone)]
pub struct GameScanReport {
    pub game_dir: PathBuf,
    pub exes: Vec<ExeInfo>,
    pub recommended_exe_idx: Option<usize>,
    pub sdl_db_files: Vec<PathBuf>,
    pub config_hints: Vec<PathBuf>,
    pub plugin_xinput_dlls: Vec<String>,
    pub plugin_dirs: Vec<PathBuf>,
    pub already_patched: bool,
    pub detected_engine: String,
    pub conflict_warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PatchManifest {
    pub installed_files: Vec<PathBuf>,
    pub backed_up_files: Vec<BackedUpFile>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackedUpFile {
    pub original: PathBuf,
    pub backup: PathBuf,
}

/// Inspect a PE executable header to determine architecture (x86/x64) and detect imported XInput DLL names.
pub fn inspect_pe(path: &Path) -> (Arch, Vec<String>) {
    let Ok(bytes) = fs::read(path) else {
        return (Arch::Unknown, Vec::new());
    };
    if bytes.len() < 0x40 || &bytes[0..2] != b"MZ" {
        return (Arch::Unknown, Vec::new());
    }
    let pe_off = u32::from_le_bytes([bytes[0x3C], bytes[0x3D], bytes[0x3E], bytes[0x3F]]) as usize;
    if pe_off + 6 > bytes.len() || &bytes[pe_off..pe_off + 4] != b"PE\0\0" {
        return (Arch::Unknown, Vec::new());
    }
    let machine = u16::from_le_bytes([bytes[pe_off + 4], bytes[pe_off + 5]]);
    let arch = match machine {
        0x8664 => Arch::X64,
        0x014C => Arch::X86,
        _ => Arch::Unknown,
    };

    // Scan ASCII strings (case-insensitive) for known XInput DLL names
    let known = [
        "xinput1_4.dll",
        "xinput1_3.dll",
        "xinput9_1_0.dll",
        "xinput1_2.dll",
        "xinput1_1.dll",
    ];
    let mut found = BTreeSet::new();
    let lowered: Vec<u8> = bytes.iter().map(|b| b.to_ascii_lowercase()).collect();
    for dll in known {
        let needle = dll.as_bytes();
        if contains_subslice(&lowered, needle) {
            found.insert(dll.to_string());
        }
    }

    (arch, found.into_iter().collect())
}

fn contains_subslice(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() || needle.len() > haystack.len() {
        return false;
    }
    haystack.windows(needle.len()).any(|w| w == needle)
}

fn is_ignored_exe(name: &str) -> bool {
    let low = name.to_lowercase();
    low.contains("unins")
        || low.contains("redist")
        || low.contains("vcredist")
        || low.contains("dxsetup")
        || low.contains("crash")
        || low.contains("report")
        || low.contains("updater")
        || low.contains("setup")
        || low.contains("unitycrashhandler")
        || low.contains("prereq")
}

/// Recursively scan a game directory (up to depth 4) for executables, XInput imports, and controller configs.
pub fn scan_game_folder(game_dir: &Path) -> Result<GameScanReport> {
    if !game_dir.is_dir() {
        return Err(anyhow!("المجلد المحدد غير موجود"));
    }

    let mut exes = Vec::new();
    let mut sdl_db_files = Vec::new();
    let mut config_hints = Vec::new();
    let mut plugin_xinput_set: BTreeSet<String> = BTreeSet::new();
    let mut plugin_dirs_set: BTreeSet<PathBuf> = BTreeSet::new();
    let mut detected_engine = "عام (Windows PC)".to_string();
    let mut conflict_warnings: Vec<String> = Vec::new();

    walk_dir(game_dir, game_dir, 0, 4, &mut |path, rel_name, depth| {
        let fname = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_lowercase();

        if fname == "unityplayer.dll" || fname.ends_with("_data") {
            detected_engine = "Unity Engine".to_string();
        } else if fname.contains("ue4") || fname.contains("ue5") || fname.contains("shipping.exe") {
            detected_engine = "Unreal Engine".to_string();
        } else if fname == "steam_api64.dll" || fname == "steam_api.dll" {
            if detected_engine == "عام (Windows PC)" {
                detected_engine = "Windows PC (Steam)".to_string();
            }
        }

        if fname == "x360ce.ini" || fname == "x360ce.exe" {
            conflict_warnings.push(format!("تم العثور على {} (قد يتعارض مع الوسيط)", fname));
        }
        if fname == "gamecontrollerdb.txt" {
            sdl_db_files.push(path.to_path_buf());
        } else if (fname.contains("input") || fname.contains("controller") || fname.contains("gamepad"))
            && (fname.ends_with(".ini") || fname.ends_with(".cfg") || fname.ends_with(".json"))
            && fname != CONFIG_FILE_NAME
        {
            if config_hints.len() < 12 {
                config_hints.push(path.to_path_buf());
            }
        } else if fname.ends_with(".dll")
            && (fname.contains("xinputinterface")
                || fname.contains("incontrol")
                || fname.contains("rewired")
                || fname.contains("sdl2"))
        {
            let (_a, imp) = inspect_pe(path);
            for d in imp {
                plugin_xinput_set.insert(d);
            }
            if let Some(parent) = path.parent() {
                plugin_dirs_set.insert(parent.to_path_buf());
            }
        } else if fname.ends_with(".exe") && !is_ignored_exe(&fname) && depth <= 3 {
            let size_bytes = fs::metadata(path).map(|m| m.len()).unwrap_or(0);
            if size_bytes >= 50_000 {
                let (arch, xinput_imports) = inspect_pe(path);
                exes.push(ExeInfo {
                    path: path.to_path_buf(),
                    rel_name: rel_name.to_string(),
                    arch,
                    xinput_imports,
                    size_bytes,
                });
            }
        }
    });

    // Sort EXEs: prefer ones with XInput imports, then largest size (main game binary)
    exes.sort_by(|a, b| {
        let a_has = !a.xinput_imports.is_empty();
        let b_has = !b.xinput_imports.is_empty();
        b_has.cmp(&a_has).then_with(|| b.size_bytes.cmp(&a.size_bytes))
    });

    let recommended_exe_idx = if exes.is_empty() { None } else { Some(0) };
    let already_patched = game_dir.join(BACKUP_DIR_NAME).join(MANIFEST_FILE_NAME).exists();

    Ok(GameScanReport {
        game_dir: game_dir.to_path_buf(),
        exes,
        recommended_exe_idx,
        sdl_db_files,
        config_hints,
        plugin_xinput_dlls: plugin_xinput_set.into_iter().collect(),
        plugin_dirs: plugin_dirs_set.into_iter().collect(),
        already_patched,
        detected_engine,
        conflict_warnings,
    })
}

fn walk_dir(
    root: &Path,
    dir: &Path,
    depth: usize,
    max_depth: usize,
    cb: &mut dyn FnMut(&Path, &str, usize),
) {
    if depth > max_depth {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
        if name == BACKUP_DIR_NAME {
            continue;
        }
        let rel = path
            .strip_prefix(root)
            .ok()
            .and_then(|p| p.to_str())
            .unwrap_or(name);
        if path.is_dir() {
            walk_dir(root, &path, depth + 1, max_depth, cb);
        } else {
            cb(&path, rel, depth);
        }
    }
}

/// Locate the compiled proxy DLL payload next to PS2PatcherRS.exe.
pub fn find_proxy_dll(arch: Arch) -> Option<PathBuf> {
    let sub = match arch {
        Arch::X64 => "x64",
        Arch::X86 => "x86",
        Arch::Unknown => "x64",
    };
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."));
    let p = exe_dir.join("payload").join(sub).join("ps2_xinput_proxy.dll");
    if p.exists() {
        Some(p)
    } else {
        None
    }
}

/// Build an SDL2 gamecontrollerdb.txt mapping line for a connected PS2 USB adapter.
pub fn make_sdl_mapping_line(vid: u16, pid: u16, name: &str, cfg: &Ps2IniConfig) -> String {
    // Windows DirectInput SDL2 GUID format: 03000000<VID_LE>0000<PID_LE>000000000000
    let vb = vid.to_le_bytes();
    let pb = pid.to_le_bytes();
    let guid = format!(
        "03000000{:02x}{:02x}0000{:02x}{:02x}000000000000",
        vb[0], vb[1], pb[0], pb[1]
    );
    let safe_name = if name.trim().is_empty() {
        "PS2 USB Gamepad".to_string()
    } else {
        name.replace(',', " ").trim().to_string()
    };
    let (rx_axis, ry_axis) = match cfg.right_axis {
        RightAxisLayout::ZAndR => ("a2", "a3"),
        RightAxisLayout::RAndZ => ("a3", "a2"),
        RightAxisLayout::UAndV => ("a4", "a5"),
    };
    let m = &cfg.button_map;
    format!(
        "{},{} (PS2Patcher),a:b{},b:b{},x:b{},y:b{},leftshoulder:b{},rightshoulder:b{},lefttrigger:b{},righttrigger:b{},back:b{},start:b{},leftstick:b{},rightstick:b{},dpup:h0.1,dpdown:h0.4,dpleft:h0.8,dpright:h0.2,leftx:a0,lefty:a1,rightx:{},righty:{},platform:Windows,",
        guid,
        safe_name,
        m[Ps2Button::Cross.index()],
        m[Ps2Button::Circle.index()],
        m[Ps2Button::Square.index()],
        m[Ps2Button::Triangle.index()],
        m[Ps2Button::L1.index()],
        m[Ps2Button::R1.index()],
        m[Ps2Button::L2.index()],
        m[Ps2Button::R2.index()],
        m[Ps2Button::Select.index()],
        m[Ps2Button::Start.index()],
        m[Ps2Button::L3.index()],
        m[Ps2Button::R3.index()],
        rx_axis,
        ry_axis,
    )
}

/// Patch a game directory: install matching xinput*.dll proxy + ps2_controller.ini + optional SDL2 DB entry.
pub fn patch_game(
    report: &GameScanReport,
    exe_idx: usize,
    cfg: &Ps2IniConfig,
    vid: u16,
    pid: u16,
    pad_name: &str,
    patch_sdl: bool,
) -> Result<Vec<String>> {
    let exe = report
        .exes
        .get(exe_idx)
        .ok_or_else(|| anyhow!("لم يتم اختيار ملف تشغيل اللعبة (.exe)"))?;
    let target_dir = exe
        .path
        .parent()
        .ok_or_else(|| anyhow!("مسار اللعبة غير صالح"))?;

    let proxy_src = find_proxy_dll(exe.arch).ok_or_else(|| {
        anyhow!(
            "ملف الوسيط payload/{}/ps2_xinput_proxy.dll غير موجود بجانب PS2PatcherRS.exe",
            match exe.arch {
                Arch::X86 => "x86",
                _ => "x64",
            }
        )
    })?;

    let backup_dir = report.game_dir.join(BACKUP_DIR_NAME);
    fs::create_dir_all(&backup_dir).context("تعذّر إنشاء مجلد النسخة الاحتياطية")?;

    let mut manifest = PatchManifest {
        installed_files: Vec::new(),
        backed_up_files: Vec::new(),
    };
    let mut actions = Vec::new();

    // Determine which xinput*.dll filenames to install (always covers Unity/InControl xinput9_1_0.dll)
    let mut dll_set: BTreeSet<String> = BTreeSet::new();
    for d in &exe.xinput_imports {
        dll_set.insert(d.clone());
    }
    for d in &report.plugin_xinput_dlls {
        dll_set.insert(d.clone());
    }
    if dll_set.is_empty() || report.detected_engine == "Unity Engine" {
        dll_set.insert("xinput1_3.dll".to_string());
        dll_set.insert("xinput1_4.dll".to_string());
        dll_set.insert("xinput9_1_0.dll".to_string());
    }
    let dll_names: Vec<String> = dll_set.into_iter().collect();

    for dll_name in &dll_names {
        let dest = target_dir.join(dll_name);
        if dest.exists() {
            let bkp = backup_dir.join(format!("orig_{}", dll_name));
            fs::copy(&dest, &bkp)?;
            manifest.backed_up_files.push(BackedUpFile {
                original: dest.clone(),
                backup: bkp,
            });
        } else {
            manifest.installed_files.push(dest.clone());
        }
        fs::copy(&proxy_src, &dest)
            .with_context(|| format!("تعذّر نسخ {} إلى مجلد اللعبة", dll_name))?;
        actions.push(format!("تم إضافة {} ({})", dll_name, exe.arch.label()));
    }

    // Also copy proxy DLLs into Unity plugin dirs (e.g. *_Data/Plugins/x86_64) when found
    for (pidx, pdir) in report.plugin_dirs.iter().enumerate() {
        if pdir == target_dir {
            continue;
        }
        for dll_name in &dll_names {
            let dest = pdir.join(dll_name);
            if dest.exists() {
                let bkp = backup_dir.join(format!("orig_plugin{}_{}", pidx, dll_name));
                fs::copy(&dest, &bkp)?;
                manifest.backed_up_files.push(BackedUpFile {
                    original: dest.clone(),
                    backup: bkp,
                });
            } else {
                manifest.installed_files.push(dest.clone());
            }
            let _ = fs::copy(&proxy_src, &dest);
        }
        actions.push(format!("تمت إضافة وسيط XInput داخل مجلد الإضافات ({})", pdir.file_name().and_then(|s| s.to_str()).unwrap_or("Plugins")));
    }

    // Write ps2_controller.ini next to the game EXE
    let ini_path = target_dir.join(CONFIG_FILE_NAME);
    if !ini_path.exists() {
        manifest.installed_files.push(ini_path.clone());
    }
    fs::write(&ini_path, cfg.to_ini_string()).context("تعذّر كتابة ps2_controller.ini")?;
    actions.push("تم حفظ ps2_controller.ini بجانب اللعبة".to_string());

    // Optionally patch SDL2 gamecontrollerdb.txt files found in the game folder
    if patch_sdl && !report.sdl_db_files.is_empty() {
        let line = make_sdl_mapping_line(vid, pid, pad_name, cfg);
        for (idx, db_path) in report.sdl_db_files.iter().enumerate() {
            if let Ok(content) = fs::read_to_string(db_path) {
                if !content.contains("(PS2Patcher)") {
                    let bkp = backup_dir.join(format!("orig_gamecontrollerdb_{}.txt", idx));
                    fs::copy(db_path, &bkp)?;
                    manifest.backed_up_files.push(BackedUpFile {
                        original: db_path.clone(),
                        backup: bkp,
                    });
                    let mut updated = content;
                    if !updated.ends_with('\n') {
                        updated.push('\n');
                    }
                    updated.push_str(&line);
                    updated.push('\n');
                    fs::write(db_path, updated)?;
                    actions.push("تم إضافة تعريف PS2 إلى gamecontrollerdb.txt".to_string());
                }
            }
        }
    }

    let manifest_path = backup_dir.join(MANIFEST_FILE_NAME);
    fs::write(&manifest_path, serde_json::to_string_pretty(&manifest)?)?;

    Ok(actions)
}

/// Remove installed PS2 proxy files and restore any original backed-up files.
pub fn uninstall_patch(game_dir: &Path) -> Result<usize> {
    let backup_dir = game_dir.join(BACKUP_DIR_NAME);
    let manifest_path = backup_dir.join(MANIFEST_FILE_NAME);
    if !manifest_path.exists() {
        return Err(anyhow!("لا يوجد تعديل مسجّل لإزالته في هذا المجلد"));
    }
    let text = fs::read_to_string(&manifest_path)?;
    let manifest: PatchManifest = serde_json::from_str(&text)?;
    let mut restored = 0usize;

    for f in manifest.installed_files {
        if f.exists() {
            let _ = fs::remove_file(&f);
            restored += 1;
        }
    }
    for b in manifest.backed_up_files {
        if b.backup.exists() {
            let _ = fs::copy(&b.backup, &b.original);
            restored += 1;
        }
    }
    let _ = fs::remove_dir_all(&backup_dir);
    Ok(restored)
}

// ---------------------------------------------------------------------------
// Live Windows winmm.dll device enumeration & polling (used inside tester UI)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct JoystickDevice {
    pub id: u32,
    pub name: String,
    pub vid: u16,
    pub pid: u16,
    pub looks_like_ps2: bool,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct RawPadState {
    pub buttons: u32,
    pub lx: f32,
    pub ly: f32,
    pub rx: f32,
    pub ry: f32,
    pub pov: u32,
}

#[cfg(windows)]
mod winmm_host {
    use super::*;

    const JOY_RETURNALL: u32 = 0x0000_00FF;
    const JOYERR_NOERROR: u32 = 0;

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

    #[repr(C)]
    struct JoyCapsW {
        w_mid: u16,
        w_pid: u16,
        sz_pname: [u16; 32],
        w_xmin: u32,
        w_xmax: u32,
        w_ymin: u32,
        w_ymax: u32,
        w_zmin: u32,
        w_zmax: u32,
        w_num_buttons: u32,
        w_period_min: u32,
        w_period_max: u32,
        w_rmin: u32,
        w_rmax: u32,
        w_umin: u32,
        w_umax: u32,
        w_vmin: u32,
        w_vmax: u32,
        w_caps: u32,
        w_max_axes: u32,
        w_num_axes: u32,
        w_max_buttons: u32,
        sz_reg_key: [u16; 32],
        sz_oem_vxd: [u16; 260],
    }

    #[link(name = "winmm")]
    extern "system" {
        fn joyGetNumDevs() -> u32;
        fn joyGetPosEx(u_joy_id: u32, pji: *mut JoyInfoEx) -> u32;
        fn joyGetDevCapsW(u_joy_id: usize, pjc: *mut JoyCapsW, cbjc: u32) -> u32;
    }

    fn utf16_to_string(buf: &[u16]) -> String {
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..len]).trim().to_string()
    }

    fn norm(v: u32) -> f32 {
        ((v as f32 / 65535.0) * 2.0 - 1.0).clamp(-1.0, 1.0)
    }

    pub fn list_devices() -> Vec<JoystickDevice> {
        let max = unsafe { joyGetNumDevs() }.min(16);
        let mut out = Vec::new();
        for id in 0..max {
            let mut info = JoyInfoEx::default();
            if unsafe { joyGetPosEx(id, &mut info) } != JOYERR_NOERROR {
                continue;
            }
            let mut caps: JoyCapsW = unsafe { std::mem::zeroed() };
            let ok = unsafe {
                joyGetDevCapsW(id as usize, &mut caps, std::mem::size_of::<JoyCapsW>() as u32)
            } == JOYERR_NOERROR;
            let name = if ok {
                let s = utf16_to_string(&caps.sz_pname);
                if s.is_empty() {
                    format!("USB Gamepad {}", id + 1)
                } else {
                    s
                }
            } else {
                format!("USB Gamepad {}", id + 1)
            };
            let vid = if ok { caps.w_mid } else { 0x0810 };
            let pid = if ok { caps.w_pid } else { 0x0001 };
            let low = name.to_lowercase();
            let looks_like_ps2 = low.contains("ps2")
                || low.contains("psx")
                || low.contains("twin usb")
                || low.contains("usb joystick")
                || low.contains("usb gamepad")
                || low.contains("dualshock")
                || vid == 0x0810
                || vid == 0x054C;
            out.push(JoystickDevice {
                id,
                name,
                vid,
                pid,
                looks_like_ps2,
            });
        }
        out
    }

    pub fn poll_device(id: u32, right_axis: RightAxisLayout) -> Option<RawPadState> {
        let mut info = JoyInfoEx::default();
        if unsafe { joyGetPosEx(id, &mut info) } != JOYERR_NOERROR {
            return None;
        }
        let (rx, ry) = match right_axis {
            RightAxisLayout::ZAndR => (norm(info.dw_zpos), norm(info.dw_rpos)),
            RightAxisLayout::RAndZ => (norm(info.dw_rpos), norm(info.dw_zpos)),
            RightAxisLayout::UAndV => (norm(info.dw_upos), norm(info.dw_vpos)),
        };
        Some(RawPadState {
            buttons: info.dw_buttons,
            lx: norm(info.dw_xpos),
            ly: norm(info.dw_ypos),
            rx,
            ry,
            pov: info.dw_pov,
        })
    }
}

#[cfg(not(windows))]
mod winmm_host {
    use super::*;
    pub fn list_devices() -> Vec<JoystickDevice> {
        Vec::new()
    }
    pub fn poll_device(_id: u32, _right_axis: RightAxisLayout) -> Option<RawPadState> {
        None
    }
}

pub use winmm_host::{list_devices, poll_device};

// ---------------------------------------------------------------------------
// Presets & Persistent Game Library (`data/library.json`)
// ---------------------------------------------------------------------------

impl Ps2IniConfig {
    pub fn preset_platformer() -> Self {
        let mut c = Self::default();
        c.deadzone = 0.12;
        c.curve = 1.0;
        c.swap_dpad_left_stick = false;
        c
    }

    pub fn preset_fps() -> Self {
        let mut c = Self::default();
        c.deadzone = 0.05;
        c.curve = 1.6;
        c.sensitivity = 1.15;
        c
    }

    pub fn preset_racing() -> Self {
        let mut c = Self::default();
        c.deadzone = 0.04;
        c.curve = 0.9;
        c.sensitivity = 1.05;
        c
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryEntry {
    pub name: String,
    pub path: PathBuf,
    pub engine: String,
    pub patched: bool,
}

fn library_path() -> PathBuf {
    let base = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("data").join("library.json")
}

pub fn load_library() -> Vec<LibraryEntry> {
    let p = library_path();
    fs::read_to_string(&p)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_library(entries: &[LibraryEntry]) {
    let p = library_path();
    if let Some(parent) = p.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(entries) {
        let _ = fs::write(&p, json);
    }
}

pub fn upsert_library_entry(entries: &mut Vec<LibraryEntry>, entry: LibraryEntry) {
    if let Some(existing) = entries.iter_mut().find(|e| e.path == entry.path) {
        *existing = entry;
    } else {
        entries.insert(0, entry);
    }
    save_library(entries);
}

pub fn read_proxy_log(exe_path: &Path) -> Option<String> {
    let dir = exe_path.parent()?;
    let log_path = dir.join("ps2_proxy_log.txt");
    let text = fs::read_to_string(log_path).ok()?;
    let lines: Vec<&str> = text.lines().rev().take(40).collect();
    Some(lines.into_iter().rev().collect::<Vec<&str>>().join("\n"))
}

pub fn save_ini_only(exe_path: &Path, cfg: &Ps2IniConfig) -> Result<PathBuf> {
    let dir = exe_path
        .parent()
        .ok_or_else(|| anyhow!("مسار اللعبة غير صالح"))?;
    let ini_path = dir.join(CONFIG_FILE_NAME);
    fs::write(&ini_path, cfg.to_ini_string()).context("تعذّر حفظ ps2_controller.ini")?;
    Ok(ini_path)
}

pub fn load_ini_from_exe(exe_path: &Path) -> Option<Ps2IniConfig> {
    let dir = exe_path.parent()?;
    let text = fs::read_to_string(dir.join(CONFIG_FILE_NAME)).ok()?;
    let mut cfg = Ps2IniConfig::default();
    for raw in text.lines() {
        let line = raw.trim();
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
            "joystick_id" => { if let Ok(n) = val.parse::<i32>() { cfg.joystick_id = n; } }
            "xinput_slot" => { if let Ok(n) = val.parse::<u32>() { cfg.xinput_slot = n.min(3); } }
            "deadzone" => { if let Ok(n) = val.parse::<f32>() { cfg.deadzone = n.clamp(0.0, 0.45); } }
            "curve" => { if let Ok(n) = val.parse::<f32>() { cfg.curve = n.clamp(0.5, 3.0); } }
            "sensitivity" => { if let Ok(n) = val.parse::<f32>() { cfg.sensitivity = n.clamp(0.5, 1.5); } }
            "invert_ly" => cfg.invert_ly = as_bool,
            "invert_ry" => cfg.invert_ry = as_bool,
            "swap_sticks" => cfg.swap_sticks = as_bool,
            "swap_dpad_left_stick" => cfg.swap_dpad_left_stick = as_bool,
            "combo_swap_dpad" => cfg.combo_swap_dpad = as_bool,
            "debug_log" => cfg.debug_log = as_bool,
            "right_axis" => {
                cfg.right_axis = match val.to_ascii_lowercase().as_str() {
                    "rz" => RightAxisLayout::RAndZ,
                    "uv" => RightAxisLayout::UAndV,
                    _ => RightAxisLayout::ZAndR,
                };
            }
            _ => {
                for btn in Ps2Button::ALL {
                    if key == btn.key() {
                        if let Ok(n) = val.parse::<u8>() {
                            if n < 32 {
                                cfg.button_map[btn.index()] = n;
                            }
                        }
                    }
                }
            }
        }
    }
    Some(cfg)
}

pub fn remove_library_entry(entries: &mut Vec<LibraryEntry>, path: &Path) {
    entries.retain(|e| e.path != path);
    save_library(entries);
}

pub fn open_folder_in_explorer(dir: &Path) {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer").arg(dir).spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = dir;
    }
}

/// Automatically discover installed Windows games across common drive/launcher directories.
pub fn auto_discover_games(extra_roots: &[PathBuf]) -> Vec<LibraryEntry> {
    let mut roots: Vec<PathBuf> = vec![
        PathBuf::from(r"C:\Games"),
        PathBuf::from(r"D:\Games"),
        PathBuf::from(r"E:\Games"),
        PathBuf::from(r"F:\Games"),
        PathBuf::from(r"C:\GOG Games"),
        PathBuf::from(r"D:\GOG Games"),
        PathBuf::from(r"E:\GOG Games"),
        PathBuf::from(r"C:\Program Files\Epic Games"),
        PathBuf::from(r"D:\Epic Games"),
        PathBuf::from(r"E:\Epic Games"),
        PathBuf::from(r"C:\Program Files (x86)\Steam\steamapps\common"),
        PathBuf::from(r"D:\SteamLibrary\steamapps\common"),
        PathBuf::from(r"E:\SteamLibrary\steamapps\common"),
        PathBuf::from(r"F:\SteamLibrary\steamapps\common"),
    ];
    for r in extra_roots {
        if !roots.contains(r) {
            roots.push(r.clone());
        }
    }

    let mut found: Vec<LibraryEntry> = Vec::new();
    let mut seen: BTreeSet<PathBuf> = BTreeSet::new();

    for root_dir in roots {
        if !root_dir.is_dir() {
            continue;
        }
        let Ok(entries) = fs::read_dir(&root_dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            if let Ok(rep) = scan_game_folder(&path) {
                if !rep.exes.is_empty() && seen.insert(path.clone()) {
                    let name = path
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("Game")
                        .to_string();
                    found.push(LibraryEntry {
                        name,
                        path,
                        engine: rep.detected_engine,
                        patched: rep.already_patched,
                    });
                }
            }
        }
    }

    found.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    found
}

pub fn clear_proxy_log(exe_path: &Path) {
    if let Some(dir) = exe_path.parent() {
        let _ = fs::remove_file(dir.join("ps2_proxy_log.txt"));
    }
}
