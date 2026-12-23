use serde::Serialize;
use tauri::Manager;

#[derive(Serialize)]
pub struct AppInfo {
    version: &'static str,
    built_at: u64,
    zone: Option<String>,
}

#[tauri::command]
pub fn get_app_info() -> AppInfo {
    let built_at = env!("TEXTPAD_BUILT_AT").parse().expect("valid build epoch");
    AppInfo {
        version: env!("CARGO_PKG_VERSION"),
        built_at,
        zone: zone_abbreviation(built_at),
    }
}

#[cfg(unix)]
fn zone_abbreviation(epoch: u64) -> Option<String> {
    let time: libc::time_t = epoch.try_into().ok()?;
    // SAFETY: tm is plain data and both pointers remain valid during localtime_r.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    if unsafe { libc::localtime_r(&time, &mut tm) }.is_null() || tm.tm_zone.is_null() {
        return None;
    }
    // SAFETY: localtime_r supplies a NUL-terminated name from the system's tzdata.
    let name = unsafe { std::ffi::CStr::from_ptr(tm.tm_zone) }
        .to_str()
        .ok()?
        .trim();
    (!name.is_empty()).then(|| name.to_string())
}

#[cfg(not(unix))]
fn zone_abbreviation(_: u64) -> Option<String> {
    None
}

#[tauri::command]
pub fn third_party_notices() -> String {
    format!(
        "{}\n\n{}",
        include_str!("../../LICENSE"),
        include_str!("../../THIRD-PARTY-NOTICES.txt")
    )
}

pub fn open(app: &tauri::AppHandle, label: &'static str) {
    // Window creation from synchronous menu handlers can deadlock on Windows.
    let app = app.clone();
    std::thread::spawn(move || {
        if let Some(window) = app.get_webview_window(label) {
            let _ = window.show();
            let _ = window.set_focus();
            return;
        }
        let (title, width, height) = if label == "about" {
            ("About Textpad", 420.0, 320.0)
        } else {
            ("Third-Party Licenses", 760.0, 600.0)
        };
        if let Err(error) = tauri::WebviewWindowBuilder::new(
            &app,
            label,
            tauri::WebviewUrl::App(format!("/{label}").into()),
        )
        .title(title)
        .inner_size(width, height)
        .center()
        .build()
        {
            eprintln!("Failed to open {label}: {error}");
        }
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn build_time_and_zone_are_valid() {
        let info = super::get_app_info();
        assert!(info.built_at > 0);
        if let Some(zone) = info.zone {
            assert!(!zone.is_empty() && !zone.contains(char::is_whitespace));
        }
    }
}
