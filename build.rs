use std::env;
use std::fs;
use std::path::{Path, PathBuf};

fn find_webview2_dll(dir: &Path) -> Option<PathBuf> {
    let entries = fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if path.is_dir() && name_str.starts_with("webview2-com-sys-") {
            let candidate = path.join("out").join("x64").join("WebView2Loader.dll");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let Ok(out_dir) = env::var("OUT_DIR") else {
        return;
    };
    let out_path = PathBuf::from(out_dir);
    // OUT_DIR = target/<profile>/build/<pkg-hash>/out
    let Some(build_dir) = out_path.parent().and_then(|p| p.parent()) else {
        return;
    };
    let Some(profile_dir) = build_dir.parent() else {
        return;
    };

    if let Some(dll_src) = find_webview2_dll(build_dir) {
        let dll_dst = profile_dir.join("WebView2Loader.dll");
        let _ = fs::copy(dll_src, dll_dst);
    }
}
