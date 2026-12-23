use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use tauri::menu::MenuItem;
use tauri::{AppHandle, Emitter, Manager, Runtime};
use tauri_plugin_dialog::{DialogExt, MessageDialogBuilder, MessageDialogButtons, MessageDialogKind};
use tauri_plugin_updater::UpdaterExt;

pub const MENU_ID: &str = "check-for-updates";
const IDLE_LABEL: &str = "Check for Updates…";
// The plugin has no timeout by default, so a stalled connection leaves the menu disabled for good.
// reqwest's timeout covers the whole request until the body is read, so the download one is long
// enough to finish on a slow line
const CHECK_TIMEOUT: Duration = Duration::from_secs(30);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(15 * 60);

/// The version installed by this process. Only then may the webview restart the app
/// (`finish_update_restart` is a command). It also lets a later Check for Updates… offer the
/// restart again instead of downloading the same version: the running process still reports the
/// old one
static INSTALLED: Mutex<Option<String>> = Mutex::new(None);

fn installed_version() -> Option<String> {
    INSTALLED.lock().ok().and_then(|v| v.clone())
}

/// AI requests whose answer is written into the text (Ask AI, Translate, Clean up). Restarting
/// while one runs would throw the answer away
static AI_EDITS: AtomicUsize = AtomicUsize::new(0);

pub struct AiEditGuard(());

impl Drop for AiEditGuard {
    fn drop(&mut self) {
        AI_EDITS.fetch_sub(1, Ordering::AcqRel);
    }
}

pub fn ai_edit() -> AiEditGuard {
    AI_EDITS.fetch_add(1, Ordering::AcqRel);
    AiEditGuard(())
}

/// The menu item doubles as the progress display: nothing else is on screen during the download,
/// and keeping it disabled stops a second run from starting
struct UpdateMenu<R: Runtime> {
    item: MenuItem<R>,
    busy: AtomicBool,
}

impl<R: Runtime> UpdateMenu<R> {
    fn show(&self, text: &str, enabled: bool) {
        let _ = self.item.set_text(text);
        let _ = self.item.set_enabled(enabled);
    }
}

/// Without a parent, macOS shows a CFUserNotification system alert at a place unrelated to the
/// Textpad window (sometimes on another display). A sheet makes clear which window it is about
fn message<R: Runtime>(app: &AppHandle<R>, text: String) -> MessageDialogBuilder<R> {
    let builder = app.dialog().message(text);
    match app.get_webview_window("main") {
        Some(window) => builder.parent(&window),
        None => builder,
    }
}

pub fn menu_item<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<MenuItem<R>> {
    let item = MenuItem::with_id(app, MENU_ID, IDLE_LABEL, true, None::<&str>)?;
    app.manage(UpdateMenu {
        item: item.clone(),
        busy: AtomicBool::new(false),
    });
    Ok(item)
}

pub fn check<R: Runtime>(app: &AppHandle<R>) {
    let Some(state) = app.try_state::<UpdateMenu<R>>() else {
        return;
    };
    // Clicks queued before the item was disabled must not start a second run
    if state.busy.swap(true, Ordering::AcqRel) {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let outcome = run(&app).await;
        let state = app.state::<UpdateMenu<R>>();
        state.show(IDLE_LABEL, true);
        state.busy.store(false, Ordering::Release);
        if let Err(message) = outcome {
            self::message(&app, message)
                .title("Could not update Textpad")
                .kind(MessageDialogKind::Error)
                .show(|_| {});
        }
    });
}

fn running_job() -> Option<&'static str> {
    let listening = crate::speech_recognition::get_speech_recognizer()
        .ok()
        .and_then(|recognizer| recognizer.lock().ok().map(|r| r.is_listening()))
        .unwrap_or(false);
    if listening {
        Some("voice input is running")
    } else if AI_EDITS.load(Ordering::Acquire) > 0 {
        Some("an AI request is running")
    } else {
        None
    }
}

/// The plugin replaces `<name>.app` when the executable is in `Contents/MacOS`, and otherwise the
/// executable's own folder: under `pnpm tauri dev` that is `target/debug`.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn app_bundle(exe: &Path) -> Option<&Path> {
    let macos = exe.parent()?;
    let contents = macos.parent()?;
    let bundle = contents.parent()?;
    (macos.file_name()? == "MacOS"
        && contents.file_name()? == "Contents"
        && bundle.extension()? == "app")
        .then_some(bundle)
}

async fn run<R: Runtime>(app: &AppHandle<R>) -> Result<(), String> {
    let state = app.state::<UpdateMenu<R>>();
    if let Some(version) = installed_version() {
        let dialog = message(
            app,
            format!("Textpad {version} is installed. Restart Textpad now to use it? Your text is saved before the restart."),
        )
        .title("Restart to finish the update")
        .buttons(MessageDialogButtons::OkCancelCustom("Restart".into(), "Later".into()));
        if tauri::async_runtime::spawn_blocking(move || dialog.blocking_show())
            .await
            .unwrap_or(false)
        {
            request_restart(app, version);
        }
        return Ok(());
    }
    state.show("Checking for Updates…", false);

    let update = app
        .updater_builder()
        .timeout(CHECK_TIMEOUT)
        .build()
        .map_err(|e| format!("Could not check for updates: {e}"))?
        .check()
        .await
        .map_err(|e| format!("Could not check for updates: {e}"))?;
    let Some(mut update) = update else {
        let current = app.package_info().version.to_string();
        message(app, format!("Textpad {current} is the newest version."))
            .title("You're up to date")
            .kind(MessageDialogKind::Info)
            .show(|_| {});
        return Ok(());
    };

    #[cfg(target_os = "macos")]
    if !tauri::utils::platform::current_exe().is_ok_and(|exe| app_bundle(&exe).is_some()) {
        return Err(format!(
            "Textpad {} is available, but this copy does not run from Textpad.app, so it cannot be replaced.",
            update.version
        ));
    }

    let question = format!(
        "Textpad {} is available. You have {}.\n\nDownload it, install it and restart Textpad now? Your text is saved before the restart.",
        update.version, update.current_version
    );
    let dialog = message(app, question)
        .title("A new version of Textpad is available")
        .buttons(MessageDialogButtons::OkCancelCustom(
            "Install and Restart".into(),
            "Later".into(),
        ));
    let install = tauri::async_runtime::spawn_blocking(move || dialog.blocking_show())
        .await
        .unwrap_or(false);
    if !install {
        return Ok(());
    }
    if let Some(job) = running_job() {
        return Err(format!(
            "Textpad {} is available, but {job}. Choose Check for Updates… again when it has finished.",
            update.version
        ));
    }

    update.timeout = Some(DOWNLOAD_TIMEOUT);
    state.show("Downloading Update…", false);
    let mut received: u64 = 0;
    let mut shown_percent = None;
    update
        .download_and_install(
            |chunk, total| {
                received += chunk as u64;
                let Some(total) = total.filter(|t| *t > 0) else {
                    return;
                };
                let percent = (received * 100 / total).min(100);
                if shown_percent != Some(percent) {
                    shown_percent = Some(percent);
                    state.show(&format!("Downloading Update… {percent}%"), false);
                }
            },
            || state.show("Installing Update…", false),
        )
        .await
        .map_err(|e| format!("Could not install Textpad {}: {e}", update.version))?;
    if let Ok(mut installed) = INSTALLED.lock() {
        *installed = Some(update.version.clone());
    }
    request_restart(app, update.version);
    Ok(())
}

/// The new Textpad.app is in place, but this process still holds the text. The window saves it
/// first (the same path as Quit) and then calls finish_update_restart; if that save fails, or
/// voice input / an AI request is running, it keeps running and the new version starts the next
/// time Textpad is opened (or after Check for Updates… offers the restart again)
fn request_restart<R: Runtime>(app: &AppHandle<R>, version: String) {
    if crate::is_frontend_ready().load(Ordering::SeqCst) {
        if let Some(window) = app.get_webview_window("main") {
            if window.emit("textpad-update-restart-requested", version).is_ok() {
                return;
            }
        }
    }
    relaunch(app, None);
}

/// Called by the window once the text is saved after an update was installed.
/// `path` is the external file open in the editor, so the new version opens it again
#[tauri::command]
pub fn finish_update_restart(app: AppHandle, path: Option<String>) -> Result<(), String> {
    if installed_version().is_none() {
        return Err("No update has been installed".into());
    }
    // A path given on the command line may be relative to the working directory, which the new
    // process started by `open` does not share
    let path = path
        .and_then(|p| std::fs::canonicalize(p).ok())
        .filter(|p| p.is_file());
    relaunch(&app, path);
    Ok(())
}

/// restart() would start the new version with the launch arguments, which reopens the file
/// Textpad was started with instead of the one being edited now
fn relaunch<R: Runtime>(app: &AppHandle<R>, path: Option<PathBuf>) {
    #[cfg(target_os = "macos")]
    if let Some(bundle) = tauri::utils::platform::current_exe()
        .ok()
        .and_then(|exe| app_bundle(&exe).map(Path::to_path_buf))
    {
        let mut open = std::process::Command::new("/usr/bin/open");
        open.arg("-n").arg(&bundle);
        if let Some(path) = &path {
            open.arg("--args").arg(path);
        }
        if open
            .stdin(std::process::Stdio::null())
            .output()
            .is_ok_and(|output| output.status.success())
        {
            app.exit(0);
            return;
        }
    }
    let _ = path;
    app.restart();
}

#[cfg(test)]
mod tests {
    use super::app_bundle;
    use std::path::Path;

    #[test]
    fn finds_the_bundle_of_an_executable_inside_it() {
        // Arrange
        let exe = Path::new("/Applications/Textpad.app/Contents/MacOS/textpad");

        // Act
        let bundle = app_bundle(exe);

        // Assert
        assert_eq!(bundle, Some(Path::new("/Applications/Textpad.app")));
    }

    #[test]
    fn rejects_development_and_bare_executables() {
        // Arrange
        let outside = [
            "/repo/src-tauri/target/debug/textpad",
            "/usr/local/bin/textpad",
            "/tmp/Contents/MacOS/textpad",
            "/tmp/Textpad/Contents/MacOS/textpad",
            "textpad",
        ];

        // Act
        let accepted: Vec<&str> = outside
            .into_iter()
            .filter(|p| app_bundle(Path::new(p)).is_some())
            .collect();

        // Assert
        assert!(accepted.is_empty(), "accepted {accepted:?}");
    }
}
