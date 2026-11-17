//! Settings 画面 (CYBERNEURA-DEV-1301) が `~/.config/textpad/config.yaml` を読み書きする部分。
//!
//! 守っている規則 (CLAUDE.md の「Settings 画面」節も参照):
//!
//! - **読み書きするのはローカルの設定ファイルだけ。** `config_override_command` が
//!   マージする値 (1Password に置いた API キー等) は書き戻さない。保存はファイルを
//!   読み直し、ユーザーが変えた項目だけを差し替える。override が与えるキーは
//!   読み取り専用で、変更はここでも拒否する。
//! - **形式は YAML のまま。** 保存は構造からファイル全体を書き直すのでコメントが消える。
//!   初回の上書き前に元のテキストを `config.yaml.bak` に残し、コメントのあるファイルは
//!   ユーザーが一度確認してから書く (`SaveOutcome::NeedsCommentConfirmation`)。
//! - **読めない・パースできないファイルには書かない** (API キーが全部消える)。
//!   書き込みは `CONFIG_WRITE_LOCK` で直列化し、一意な名前の一時ファイルに書き切って
//!   rename する。config.yaml が symlink ならリンク先を書き換えてリンクを保つ。
//! - **秘密はフロントへ返さない。** API キー・トークンは「設定されているか」だけを返す。
//! - 旧形式の大文字キー (`ANTHROPIC_API_KEY` 等) は読む時に小文字として扱い、その項目を
//!   変えた時は大文字のキーも消す (残すと小文字が無くなった時に古い値が復活する)。
//!
//! Tauri にも config.rs の他の部分にも依存しないので、単体でテストできる。

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use serde_yaml::{Mapping, Value};

/// このプロセスからの config.yaml への書き込みを直列化する。保存は「読む → 変える →
/// rename」をこのロックの中で行う。
static CONFIG_WRITE_LOCK: Mutex<()> = Mutex::new(());

pub const CONFIG_OVERRIDE_COMMAND_KEY: &str = "config_override_command";

/// 秘密の項目。値はフロントに返さない。
pub const SECRET_FIELDS: [&str; 4] = [
    "d_ytyng_api_token",
    "google_gemini_api_key",
    "anthropic_api_key",
    "openai_api_key",
];

/// 選べる LLM プロバイダー (lib.rs の match と揃える)。未設定は anthropic。
pub const LLM_PROVIDERS: [&str; 2] = ["anthropic", "gemini"];

/// エディタの表示設定。フロントはローカルの config.yaml からしか読まない
/// (`get_frontend_config` は override を適用しない) ので、override の対象外として扱う。
pub const LOCAL_ONLY_FIELDS: [&str; 2] = ["auto_completion_enabled", "show_invisibles"];

/// ローカルに `config_override_command` があるのにマージ済み設定を作れなかった
/// (1Password がロック中、コマンドの失敗等) 時に、override 由来として扱うキー。
/// どのキーを override が与えるか分からないので、コマンドとローカル専用の項目以外を
/// ロックする。上書きされる値を「変えた」ように見せても効かないだけなので。
pub const OVERRIDE_UNKNOWN_KEYS: [&str; 5] = [
    "d_ytyng_api_token",
    "google_gemini_api_key",
    "anthropic_api_key",
    "openai_api_key",
    "llm_provider",
];

fn lock_config_writes() -> std::sync::MutexGuard<'static, ()> {
    // 書き込みは rename なので、保持中の panic でファイルが半端に残ることはない
    CONFIG_WRITE_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// フォームに出すローカルの値。秘密の中身は含めない。
#[derive(Debug, Default, Serialize, PartialEq)]
pub struct LocalSettings {
    pub llm_provider: Option<String>,
    pub auto_completion_enabled: Option<bool>,
    pub show_invisibles: Option<bool>,
    pub config_override_command: Option<String>,
    /// キーがファイルにあるか (値が空・不正でも true)。フォームが Reset で消せるように
    pub config_override_command_present: bool,
    /// 値の入っている秘密の項目名 (`SECRET_FIELDS` のうち)
    pub secrets_set: Vec<String>,
    /// 想定外の型の値 (キーと説明)。フォームは説明を出し、ユーザーが置き換えるまで触らない
    pub invalid: Vec<FieldMessage>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct FieldMessage {
    pub field: String,
    pub message: String,
}

/// 保存要求の 1 項目。要求に無い項目はそのまま残す。
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(tag = "op", content = "value", rename_all = "snake_case")]
pub enum Change<T> {
    /// この値を書く
    Set(T),
    /// キーを消す (= 既定値に戻す)
    Unset,
}

/// Settings 画面からの保存要求。ユーザーが触った項目だけが入る。
#[derive(Debug, Default, Clone, Deserialize)]
#[serde(default)]
pub struct SettingsPatch {
    pub d_ytyng_api_token: Option<Change<String>>,
    pub google_gemini_api_key: Option<Change<String>>,
    pub anthropic_api_key: Option<Change<String>>,
    pub openai_api_key: Option<Change<String>>,
    pub llm_provider: Option<Change<String>>,
    pub config_override_command: Option<Change<String>>,
    pub auto_completion_enabled: Option<Change<bool>>,
    pub show_invisibles: Option<Change<bool>>,
}

impl SettingsPatch {
    /// (キー, 変更) の一覧。値は YAML の値に揃えてある。
    fn fields(&self) -> Vec<(&'static str, Option<Change<Value>>)> {
        fn text(c: &Option<Change<String>>) -> Option<Change<Value>> {
            c.as_ref().map(|c| match c {
                Change::Set(s) => Change::Set(Value::String(s.trim().to_string())),
                Change::Unset => Change::Unset,
            })
        }
        fn flag(c: &Option<Change<bool>>) -> Option<Change<Value>> {
            c.as_ref().map(|c| match c {
                Change::Set(b) => Change::Set(Value::Bool(*b)),
                Change::Unset => Change::Unset,
            })
        }
        vec![
            ("d_ytyng_api_token", text(&self.d_ytyng_api_token)),
            ("google_gemini_api_key", text(&self.google_gemini_api_key)),
            ("anthropic_api_key", text(&self.anthropic_api_key)),
            ("openai_api_key", text(&self.openai_api_key)),
            ("llm_provider", text(&self.llm_provider)),
            (
                CONFIG_OVERRIDE_COMMAND_KEY,
                text(&self.config_override_command),
            ),
            (
                "auto_completion_enabled",
                flag(&self.auto_completion_enabled),
            ),
            ("show_invisibles", flag(&self.show_invisibles)),
        ]
    }
}

/// 保存の結果。
#[derive(Debug, Serialize, PartialEq)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum SaveOutcome {
    /// 書いた (`changed` が false なら変更なしでファイルに触れていない)
    Saved {
        path: String,
        changed: bool,
        /// この保存でバックアップを作った場合、そのパス
        backup_created: Option<String>,
    },
    /// コメントのあるファイルで、保存するとコメントが消える。何も書いていない。
    /// フロントがユーザーに確認し、`allow_drop_comments` を付けて保存し直す
    NeedsCommentConfirmation,
}

/// `key` の値。小文字のキーが無ければ旧形式の大文字のキーを見る (config.rs の normalize_keys と同じ優先順)。
fn get_normalized<'a>(doc: &'a Mapping, key: &str) -> Option<&'a Value> {
    doc.get(key).or_else(|| {
        doc.iter()
            .find(|(k, _)| {
                k.as_str()
                    .is_some_and(|k| k != key && k.to_lowercase() == key)
            })
            .map(|(_, v)| v)
    })
}

/// パース済みのローカル設定からフォームの値を読む。
pub fn read_local_settings(doc: &Mapping) -> LocalSettings {
    let mut out = LocalSettings::default();
    let mut invalid = |field: &str, message: String| {
        out.invalid.push(FieldMessage {
            field: field.into(),
            message,
        })
    };
    let mut string = |key: &str| -> Option<String> {
        match get_normalized(doc, key) {
            None | Some(Value::Null) => None,
            Some(Value::String(s)) => Some(s.clone()),
            Some(_) => {
                invalid(key, format!("{key} in the file is not a string"));
                None
            }
        }
    };
    let llm_provider = string("llm_provider");
    let command = string(CONFIG_OVERRIDE_COMMAND_KEY);
    let secrets: Vec<String> = SECRET_FIELDS
        .iter()
        .filter(|key| string(key).is_some_and(|v| !v.trim().is_empty()))
        .map(|key| key.to_string())
        .collect();
    out.llm_provider = llm_provider;
    out.config_override_command = command;
    out.config_override_command_present =
        get_normalized(doc, CONFIG_OVERRIDE_COMMAND_KEY).is_some();
    out.secrets_set = secrets;
    // config.rs の lenient_bool と同じく、文字列の true / false も受け付ける
    let flag = |key: &str, out: &mut LocalSettings| match get_normalized(doc, key) {
        None | Some(Value::Null) => None,
        Some(Value::Bool(b)) => Some(*b),
        Some(Value::String(s)) => Some(s.trim().eq_ignore_ascii_case("true")),
        Some(_) => {
            out.invalid.push(FieldMessage {
                field: key.into(),
                message: format!("{key} in the file is not true / false"),
            });
            None
        }
    };
    out.auto_completion_enabled = flag("auto_completion_enabled", &mut out);
    out.show_invisibles = flag("show_invisibles", &mut out);
    out
}

/// override の YAML が値を与えるキー (小文字)。マッピングは中へ降り (マージが再帰するため)、
/// それ以外は 1 つの葉。コマンド自身と、override が効かないローカル専用の項目は除く。
pub fn override_key_paths(overrides: &Mapping) -> Vec<String> {
    fn walk(map: &Mapping, prefix: &str, out: &mut Vec<String>) {
        for (key, value) in map {
            let key = match key {
                Value::String(s) => s.clone(),
                other => match serde_yaml::to_string(other) {
                    Ok(s) => s.trim().to_string(),
                    Err(_) => continue,
                },
            };
            // トップレベルは config.rs の normalize_keys で小文字になる
            let key = if prefix.is_empty() {
                key.to_lowercase()
            } else {
                key
            };
            let path = if prefix.is_empty() {
                key
            } else {
                format!("{prefix}.{key}")
            };
            match value {
                Value::Mapping(inner) if !inner.is_empty() => walk(inner, &path, out),
                _ => out.push(path),
            }
        }
    }
    let mut out = Vec::new();
    walk(overrides, "", &mut out);
    out.retain(|key| {
        key != CONFIG_OVERRIDE_COMMAND_KEY && !LOCAL_ONLY_FIELDS.contains(&key.as_str())
    });
    out.sort();
    out.dedup();
    out
}

/// `field` の値が override から来るか (その項目自身か親が上書きされている)。
pub fn is_overridden(override_keys: &[String], field: &str) -> bool {
    override_keys.iter().any(|key| {
        key == field
            || field
                .strip_prefix(key.as_str())
                .is_some_and(|rest| rest.starts_with('.'))
    })
}

/// 構造から書き直すと消える YAML コメントがあるか。行頭か空白の後の `#` をコメントと
/// みなす。クォートは解釈しないので文字列中の `" #"` も数えるが、確認が 1 回増える
/// だけなので安全側。
pub fn has_comments(text: &str) -> bool {
    text.lines().any(|line| {
        line.trim_start().starts_with('#') || line.contains(" #") || line.contains("\t#")
    })
}

fn single_line(what: &str, value: &str) -> Result<(), String> {
    if value.contains(['\n', '\r', '\0']) {
        return Err(format!("{what} must be a single line"));
    }
    Ok(())
}

pub fn validate_command(value: &str) -> Result<(), String> {
    if value.trim().is_empty() {
        return Err("Enter a command, or reset it to remove the override".into());
    }
    single_line("The command", value)?;
    match shlex::split(value) {
        Some(parts) if !parts.is_empty() => Ok(()),
        _ => Err("The command has an unclosed quote".into()),
    }
}

pub fn validate_secret(value: &str) -> Result<(), String> {
    if value.trim().is_empty() {
        return Err("Enter the value, or remove it".into());
    }
    single_line("The value", value)?;
    if value.trim().contains(char::is_whitespace) {
        return Err("The value has no spaces".into());
    }
    Ok(())
}

pub fn validate_provider(value: &str) -> Result<(), String> {
    if !LLM_PROVIDERS.contains(&value.trim()) {
        return Err(format!("Choose one of: {}", LLM_PROVIDERS.join(", ")));
    }
    Ok(())
}

fn validate(field: &str, value: &Value) -> Result<(), String> {
    let text = value.as_str().unwrap_or("");
    match field {
        CONFIG_OVERRIDE_COMMAND_KEY => validate_command(text),
        "llm_provider" => validate_provider(text),
        "auto_completion_enabled" | "show_invisibles" => Ok(()),
        _ => validate_secret(text),
    }
}

/// `patch` を検証してローカル設定 `doc` に適用する。
///
/// 問題は全部まとめて返す (フォームが項目の横に出せるように)。1 つでもあれば
/// `doc` は変えない。
pub fn apply_patch(
    doc: &mut Mapping,
    patch: &SettingsPatch,
    override_keys: &[String],
) -> Result<(), Vec<FieldMessage>> {
    let fields = patch.fields();
    let mut errors = Vec::new();
    for (field, change) in &fields {
        let Some(change) = change else { continue };
        if is_overridden(override_keys, field) {
            errors.push(FieldMessage {
                field: field.to_string(),
                message: format!(
                    "{field} is (or may be) provided by config_override_command (1Password etc.); change it there"
                ),
            });
        } else if let Change::Set(value) = change {
            if let Err(message) = validate(field, value) {
                errors.push(FieldMessage {
                    field: field.to_string(),
                    message,
                });
            }
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    for (field, change) in fields {
        let Some(change) = change else { continue };
        // 旧形式の大文字キーは消す (残すと、小文字を消した時に古い値が復活する)
        doc.retain(|k, _| {
            !k.as_str()
                .is_some_and(|k| k != field && k.to_lowercase() == field)
        });
        match change {
            Change::Unset => {
                doc.remove(field);
            }
            Change::Set(value) => match doc.get_mut(field) {
                // 既存のキーはその場で差し替え (ファイルの並びを保つ)、無ければ末尾に足す
                Some(slot) => *slot = value,
                None => {
                    doc.insert(Value::String(field.to_string()), value);
                }
            },
        }
    }
    Ok(())
}

/// `path` が symlink (dotfiles 管理の設定) でも、リンク先を書き換えてリンクを保つため
/// の書き込み先。リンク切れでもリンク先に作る。
pub fn resolve_write_target(path: &Path) -> Result<PathBuf, String> {
    if let Ok(real) = std::fs::canonicalize(path) {
        return Ok(real);
    }
    // リンク切れ。最後のリンク先まで辿る (1 段だけだと、多段のリンクの途中のリンクを
    // rename で普通のファイルに置き換えてしまう)。循環は段数の上限で止める
    let mut target = path.to_path_buf();
    let mut hops = 0;
    while let Ok(link) = std::fs::read_link(&target) {
        hops += 1;
        if hops > 40 {
            return Err(format!(
                "Too many levels of symbolic links: {}",
                path.display()
            ));
        }
        target = if link.is_absolute() {
            link
        } else {
            target.parent().map(|p| p.join(&link)).unwrap_or(link)
        };
    }
    if let Some(dir) = target.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("Failed to create {}: {}", dir.display(), e))?;
    }
    Ok(target)
}

/// `target` と同じディレクトリに、まだ存在しない一時ファイルの名前を作る。
/// 固定名にすると、そこに置かれた symlink を辿って別のファイル (設定本体を含む) を
/// 切り詰めうるので、プロセス ID と時刻と連番で一意にし、`create_new` で開く。
fn unique_temp_path(target: &Path) -> PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let name = target
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "config.yaml".into());
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    target.with_file_name(format!(
        ".{name}.{}-{nanos}-{}.tmp",
        std::process::id(),
        SEQ.fetch_add(1, Ordering::Relaxed)
    ))
}

/// 中身を一時ファイルに書き切ってから rename する。パーミッションは常に 600
/// (API キーが平文で入りうるため)。一時ファイルは `create_new` (O_EXCL) で作る。
fn write_file_atomically(target: &Path, content: &str) -> Result<(), String> {
    let temp = unique_temp_path(target);
    let result = (|| -> std::io::Result<()> {
        use std::io::Write;
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&temp)?;
        // mode は umask で更に絞られるだけだが、所有者ビットが落ちる異常な umask に備える
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
        }
        file.write_all(content.as_bytes())?;
        file.sync_all()?;
        std::fs::rename(&temp, target)
    })();
    if let Err(e) = result {
        let _ = std::fs::remove_file(&temp);
        return Err(format!("Failed to write {}: {}", target.display(), e));
    }
    Ok(())
}

/// Settings 画面が最初に上書きする前のファイルを残すバックアップのパス。
pub fn backup_path_for(target: &Path) -> PathBuf {
    let name = target
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "config.yaml".into());
    target.with_file_name(format!("{name}.bak"))
}

/// バックアップが無ければ作る。既にあれば触らない (最初の保存より前の状態こそ残す価値がある)。
/// 書き切ってから rename するので、失敗で途中までの `.bak` が残ることはない。
fn write_backup_once(target: &Path, original: &str) -> Result<Option<PathBuf>, String> {
    let backup = backup_path_for(target);
    if std::fs::symlink_metadata(&backup).is_ok() {
        return Ok(None);
    }
    write_file_atomically(&backup, original)?;
    Ok(Some(backup))
}

/// ローカル設定のテキストをパースする。マッピングでなければエラー (呼び出し側は書かない)。
pub fn parse_local(text: &str) -> Result<Mapping, String> {
    let value: Value = serde_yaml::from_str(text).map_err(|e| {
        format!(
            "config.yaml could not be parsed, so the Settings window will not save over it. Fix it in a text editor first: {e}"
        )
    })?;
    match value {
        Value::Mapping(map) => Ok(map),
        // コメントだけ・空のファイルは null になる
        Value::Null => Ok(Mapping::new()),
        _ => Err(
            "config.yaml is not a YAML mapping, so the Settings window will not save over it"
                .into(),
        ),
    }
}

/// `path` の設定ファイルへ `patch` を保存する。ファイルが無ければ空の設定から作る。
///
/// ロックの中でファイルを読み直すので、フォームを開いた時点ではなく今のディスクの
/// 内容に変更を当て、触ったキーだけが変わる。
pub fn save_patch(
    path: &Path,
    patch: &SettingsPatch,
    override_keys: &[String],
    allow_drop_comments: bool,
) -> Result<SaveOutcome, String> {
    let _guard = lock_config_writes();
    let original = match std::fs::read_to_string(path) {
        Ok(text) => Some(text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(format!("Failed to read {}: {}", path.display(), e)),
    };
    let mut doc = parse_local(original.as_deref().unwrap_or(""))?;
    let before = doc.clone();
    apply_patch(&mut doc, patch, override_keys).map_err(|errors| {
        errors
            .iter()
            .map(|e| format!("{}: {}", e.field, e.message))
            .collect::<Vec<_>>()
            .join("\n")
    })?;
    if doc == before {
        return Ok(SaveOutcome::Saved {
            path: path.display().to_string(),
            changed: false,
            backup_created: None,
        });
    }
    if original.as_deref().is_some_and(has_comments) && !allow_drop_comments {
        return Ok(SaveOutcome::NeedsCommentConfirmation);
    }
    let text = serde_yaml::to_string(&Value::Mapping(doc.clone()))
        .map_err(|e| format!("Failed to write the settings as YAML: {e}"))?;
    // 書いた結果が同じ構造に読み戻せなければ置き換えない
    if parse_local(&text)? != doc {
        return Err("The settings did not survive a YAML round trip, so nothing was saved".into());
    }
    let target = resolve_write_target(path)?;
    let backup = match &original {
        Some(original) => write_backup_once(&target, original)?,
        None => None,
    };
    write_file_atomically(&target, &text)?;
    Ok(SaveOutcome::Saved {
        path: target.display().to_string(),
        changed: true,
        backup_created: backup.map(|p| p.display().to_string()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn yaml(text: &str) -> Mapping {
        parse_local(text).unwrap()
    }

    fn set(value: &str) -> Option<Change<String>> {
        Some(Change::Set(value.to_string()))
    }

    /// テストごとの一時ディレクトリ (依存を増やさないため自前で作る)
    fn temp_config(name: &str, content: Option<&str>) -> (PathBuf, PathBuf) {
        let dir = std::env::temp_dir().join(format!(
            "textpad-settings-test-{}-{}",
            std::process::id(),
            name
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.yaml");
        if let Some(content) = content {
            std::fs::write(&path, content).unwrap();
        }
        (dir, path)
    }

    #[test]
    fn reads_local_values_without_the_secrets() {
        let doc = yaml(
            "ANTHROPIC_API_KEY: a-secret\nopenai_api_key: ''\nllm_provider: gemini\nshow_invisibles: 'false'\nauto_completion_enabled: true\n",
        );
        let local = read_local_settings(&doc);
        assert_eq!(local.secrets_set, ["anthropic_api_key"]);
        assert_eq!(local.llm_provider.as_deref(), Some("gemini"));
        assert_eq!(local.show_invisibles, Some(false));
        assert_eq!(local.auto_completion_enabled, Some(true));
        let json = serde_json::to_string(&local).unwrap();
        assert!(
            !json.contains("a-secret"),
            "secrets must not reach the frontend"
        );
    }

    #[test]
    fn reports_values_of_the_wrong_type() {
        let local = read_local_settings(&yaml("show_invisibles: [1]\nllm_provider: 3\n"));
        let fields: Vec<_> = local.invalid.iter().map(|f| f.field.as_str()).collect();
        assert_eq!(fields, ["llm_provider", "show_invisibles"]);
    }

    #[test]
    fn override_paths_are_lowercase_and_skip_local_only_keys() {
        let keys = override_key_paths(&yaml(
            "ANTHROPIC_API_KEY: a\nshow_invisibles: false\nconfig_override_command: x\nllm_provider: gemini\n",
        ));
        assert_eq!(keys, ["anthropic_api_key", "llm_provider"]);
        assert!(is_overridden(&keys, "anthropic_api_key"));
        assert!(!is_overridden(&keys, "openai_api_key"));
    }

    #[test]
    fn patch_changes_only_the_touched_keys_and_drops_legacy_keys() {
        let mut doc = yaml("OPENAI_API_KEY: old\nllm_provider: anthropic\nextra: keep\n");
        let patch = SettingsPatch {
            openai_api_key: set(" sk-new "),
            show_invisibles: Some(Change::Set(false)),
            llm_provider: Some(Change::Unset),
            ..Default::default()
        };
        apply_patch(&mut doc, &patch, &[]).unwrap();
        // (順序はここでは問わない。大文字のキーを消した後の並びは Mapping の実装次第)
        assert_eq!(
            doc,
            yaml("extra: keep\nopenai_api_key: sk-new\nshow_invisibles: false\n")
        );
        // 大文字のキーしか無い項目を消すと、大文字のキーも消える
        let mut doc = yaml("D_YTYNG_API_TOKEN: t\n");
        let patch = SettingsPatch {
            d_ytyng_api_token: Some(Change::Unset),
            ..Default::default()
        };
        apply_patch(&mut doc, &patch, &[]).unwrap();
        assert!(doc.is_empty());
    }

    #[test]
    fn patch_rejects_overridden_and_invalid_fields() {
        let mut doc = yaml("llm_provider: anthropic\n");
        let before = doc.clone();
        let patch = SettingsPatch {
            google_gemini_api_key: set("g"),
            llm_provider: set("openai"),
            config_override_command: set("op read \"x"),
            openai_api_key: set("sk 1"),
            ..Default::default()
        };
        let errors = apply_patch(&mut doc, &patch, &["google_gemini_api_key".into()]).unwrap_err();
        let fields: Vec<_> = errors.iter().map(|e| e.field.as_str()).collect();
        assert_eq!(
            fields,
            [
                "google_gemini_api_key",
                "openai_api_key",
                "llm_provider",
                "config_override_command"
            ]
        );
        assert_eq!(doc, before, "nothing is applied when a field is rejected");
    }

    #[test]
    fn patch_deserializes_from_the_frontend_shape() {
        let patch: SettingsPatch = serde_json::from_str(
            r#"{"show_invisibles":{"op":"set","value":false},"openai_api_key":{"op":"unset"}}"#,
        )
        .unwrap();
        assert_eq!(patch.show_invisibles, Some(Change::Set(false)));
        assert_eq!(patch.openai_api_key, Some(Change::Unset));
        assert_eq!(patch.llm_provider, None);
    }

    #[test]
    fn save_round_trips_and_keeps_a_backup_once() {
        let original = "anthropic_api_key: a\nllm_provider: anthropic\n";
        let (dir, path) = temp_config("roundtrip", Some(original));
        let patch = SettingsPatch {
            llm_provider: set("gemini"),
            ..Default::default()
        };
        let SaveOutcome::Saved {
            changed,
            backup_created,
            ..
        } = save_patch(&path, &patch, &[], false).unwrap()
        else {
            panic!("expected a save");
        };
        assert!(changed);
        let backup = PathBuf::from(backup_created.expect("first save keeps a backup"));
        assert_eq!(std::fs::read_to_string(&backup).unwrap(), original);
        let saved = parse_local(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let mut expected = parse_local(original).unwrap();
        expected.insert("llm_provider".into(), "gemini".into());
        assert_eq!(
            saved, expected,
            "structure -> YAML -> structure is lossless"
        );

        let patch = SettingsPatch {
            show_invisibles: Some(Change::Set(true)),
            ..Default::default()
        };
        let outcome = save_patch(&path, &patch, &[], false).unwrap();
        assert!(matches!(
            outcome,
            SaveOutcome::Saved {
                backup_created: None,
                ..
            }
        ));
        assert_eq!(std::fs::read_to_string(&backup).unwrap(), original);
        let leftovers = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .count();
        assert_eq!(leftovers, 0, "temp files are renamed away");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn save_creates_a_missing_file_without_a_backup() {
        let (dir, path) = temp_config("missing", None);
        let patch = SettingsPatch {
            show_invisibles: Some(Change::Set(false)),
            ..Default::default()
        };
        let outcome = save_patch(&path, &patch, &[], false).unwrap();
        assert!(matches!(
            outcome,
            SaveOutcome::Saved {
                changed: true,
                backup_created: None,
                ..
            }
        ));
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "show_invisibles: false\n"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn save_asks_before_dropping_comments() {
        let original = "# my notes\nllm_provider: anthropic\n";
        let (dir, path) = temp_config("comments", Some(original));
        let patch = SettingsPatch {
            llm_provider: set("gemini"),
            ..Default::default()
        };
        assert_eq!(
            save_patch(&path, &patch, &[], false).unwrap(),
            SaveOutcome::NeedsCommentConfirmation
        );
        assert_eq!(std::fs::read_to_string(&path).unwrap(), original);
        save_patch(&path, &patch, &[], true).unwrap();
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "llm_provider: gemini\n"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn save_refuses_a_broken_file_and_skips_no_op_saves() {
        let (dir, path) = temp_config("broken", Some("llm_provider: [\n"));
        let patch = SettingsPatch {
            llm_provider: set("gemini"),
            ..Default::default()
        };
        assert!(save_patch(&path, &patch, &[], true).is_err());
        assert!(!backup_path_for(&path).exists());
        std::fs::write(&path, "# c\nllm_provider: gemini\n").unwrap();
        let outcome = save_patch(&path, &patch, &[], false).unwrap();
        assert!(matches!(outcome, SaveOutcome::Saved { changed: false, .. }));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn save_never_writes_override_values() {
        let (dir, path) = temp_config("override", Some("llm_provider: anthropic\n"));
        let keys = override_key_paths(&yaml("anthropic_api_key: a-from-1password\n"));
        let patch = SettingsPatch {
            llm_provider: set("gemini"),
            ..Default::default()
        };
        save_patch(&path, &patch, &keys, false).unwrap();
        assert!(!std::fs::read_to_string(&path)
            .unwrap()
            .contains("anthropic_api_key"));
        let patch = SettingsPatch {
            anthropic_api_key: set("a-local"),
            ..Default::default()
        };
        assert!(save_patch(&path, &patch, &keys, false).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn unknown_override_locks_everything_but_the_command_and_local_only_keys() {
        let keys: Vec<String> = OVERRIDE_UNKNOWN_KEYS
            .iter()
            .map(|k| k.to_string())
            .collect();
        let mut doc = yaml("config_override_command: op read x\n");
        let patch = SettingsPatch {
            llm_provider: set("gemini"),
            ..Default::default()
        };
        assert!(apply_patch(&mut doc, &patch, &keys).is_err());
        let patch = SettingsPatch {
            config_override_command: set("op read y"),
            show_invisibles: Some(Change::Set(false)),
            ..Default::default()
        };
        apply_patch(&mut doc, &patch, &keys).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_planted_symlink_is_never_written_through() {
        let (dir, path) = temp_config("planted", Some("llm_provider: anthropic\n"));
        let victim = dir.join("victim.txt");
        std::fs::write(&victim, "keep me\n").unwrap();
        for name in ["config.yaml.tmp", ".config.yaml.tmp", "config.yaml.bak.tmp"] {
            std::os::unix::fs::symlink(&victim, dir.join(name)).unwrap();
        }
        let patch = SettingsPatch {
            llm_provider: set("gemini"),
            ..Default::default()
        };
        save_patch(&path, &patch, &[], false).unwrap();
        assert_eq!(std::fs::read_to_string(&victim).unwrap(), "keep me\n");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn save_through_a_symlink_keeps_the_link_and_is_private() {
        use std::os::unix::fs::PermissionsExt;
        let (dir, _) = temp_config("symlink", None);
        let real_dir = dir.join("dotfiles");
        std::fs::create_dir_all(&real_dir).unwrap();
        let real = real_dir.join("textpad.yaml");
        std::fs::write(&real, "llm_provider: anthropic\n").unwrap();
        std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o644)).unwrap();
        let link = dir.join("link.yaml");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        let patch = SettingsPatch {
            llm_provider: set("gemini"),
            ..Default::default()
        };
        save_patch(&link, &patch, &[], false).unwrap();
        assert!(std::fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink());
        assert_eq!(
            std::fs::read_to_string(&real).unwrap(),
            "llm_provider: gemini\n"
        );
        for file in [real.clone(), backup_path_for(&real)] {
            let mode = std::fs::metadata(&file).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600, "{}", file.display());
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_dangling_symlink_chain_is_followed_to_the_end() {
        let dir = std::env::temp_dir().join(format!("settings-chain-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let first = dir.join("first.yml");
        let alias = dir.join("alias.yml");
        let real = dir.join("sub").join("real.yml");
        std::os::unix::fs::symlink(&alias, &first).unwrap();
        std::os::unix::fs::symlink(&real, &alias).unwrap();
        assert_eq!(resolve_write_target(&first).unwrap(), real);
        let looped = dir.join("loop.yml");
        std::os::unix::fs::symlink(&looped, &looped).unwrap();
        assert!(resolve_write_target(&looped).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
