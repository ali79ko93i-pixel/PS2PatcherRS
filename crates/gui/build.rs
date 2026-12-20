fn main() {
    #[cfg(windows)]
    {
        let ico = std::path::Path::new("assets/ps2bridge.ico");
        if ico.exists() {
            let mut res = winres::WindowsResource::new();
            res.set_icon("assets/ps2bridge.ico");
            res.set("ProductName", "PS2BridgeRS");
            res.set("FileDescription", "PS2 to DualShock 4 / Xbox 360 Bridge");
            res.set("FileVersion", "1.0.0.0");
            res.set("ProductVersion", "1.0.0.0");
            let _ = res.compile();
        }
    }
}
