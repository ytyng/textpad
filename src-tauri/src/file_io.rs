use std::fs::{self, OpenOptions, Permissions};
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// 同じディレクトリに書き切ってから置き換え、書き込み失敗時は元のファイルを残す。
pub(crate) fn write_atomically(
    target: &Path,
    content: &str,
    permissions: Option<Permissions>,
    expected: Option<&str>,
) -> Result<(), String> {
    static SEQUENCE: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let temp = target.with_file_name(format!(
        ".textpad-{}-{nanos}-{}.tmp",
        std::process::id(),
        SEQUENCE.fetch_add(1, Ordering::Relaxed)
    ));

    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    let permissions = {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        options.mode(0o600);
        Some(permissions.unwrap_or_else(|| Permissions::from_mode(0o600)))
    };

    let write_error = |err| format!("Failed to write {}: {err}", target.display());
    let mut file = options.open(&temp).map_err(write_error)?;
    let result = (|| -> std::io::Result<()> {
        file.write_all(content.as_bytes())?;
        if let Some(permissions) = permissions {
            file.set_permissions(permissions)?;
        }
        file.sync_all()?;
        drop(file);
        if let Some(expected) = expected {
            if fs::read_to_string(target)? != expected {
                return Err(std::io::Error::other(
                    "File changed outside Textpad. Copy your edits or undo them before switching files.",
                ));
            }
        }
        fs::rename(&temp, target)
    })();

    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result.map_err(write_error)
}
