// Declares Linkstone's commands so Tauri generates one `allow-<command>` permission each
// (ARCHITECTURE 4.1), and embeds the Windows manifest: 64-bit, as invoker, Common Controls
// v6, per-monitor DPI aware, long paths.

include!("src/command_names.rs");

fn main() {
    let _ = WRITE_COMMANDS;
    let windows = tauri_build::WindowsAttributes::new()
        .app_manifest(include_str!("windows/linkstone.exe.manifest"));
    let attributes = tauri_build::Attributes::new()
        .windows_attributes(windows)
        .app_manifest(tauri_build::AppManifest::new().commands(COMMANDS));
    tauri_build::try_build(attributes).expect("tauri-build failed");
}
