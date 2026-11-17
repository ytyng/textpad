use serde::{Deserialize, Deserializer, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant, SystemTime};
use tokio::sync::Mutex;

/// 値のコマンドを実行し、その stdout (YAML) をローカル設定へマージするトップレベルキー。
pub const CONFIG_OVERRIDE_COMMAND_KEY: &str = "config_override_command";

const OVERRIDE_COMMAND_TIMEOUT_SECS: u64 = 60;

const STDERR_MAX_CHARS: usize = 300;

/// 取得失敗をキャッシュしておく時間。自動補完は入力のたびに設定を読むため、
/// 失敗を即リトライすると 1Password の認証ダイアログが連続で出てしまう。
const FAILURE_RETRY_INTERVAL: Duration = Duration::from_secs(60);

/// キーは小文字 (snake_case)。旧形式の大文字キーは `normalize_keys` で小文字にしてから読む。
#[derive(Debug, Default, Deserialize)]
pub struct Config {
    pub google_gemini_api_key: Option<String>,
    pub d_ytyng_api_token: Option<String>,
    pub anthropic_api_key: Option<String>,
    pub openai_api_key: Option<String>,
    pub llm_provider: Option<String>,
    #[serde(default, deserialize_with = "lenient_bool")]
    pub auto_completion_enabled: Option<bool>,
    #[serde(default, deserialize_with = "lenient_bool")]
    pub show_invisibles: Option<bool>,
}

/// フロントエンドに渡す設定。API キー等の機密は含めない。
#[derive(Debug, Serialize)]
pub struct FrontendConfig {
    pub auto_completion_enabled: Option<bool>,
    pub show_invisibles: Option<bool>,
}

impl From<&Config> for FrontendConfig {
    fn from(config: &Config) -> Self {
        Self {
            auto_completion_enabled: config.auto_completion_enabled,
            show_invisibles: config.show_invisibles,
        }
    }
}

/// 旧フロントエンドのパーサーは `"false"` のようなクォート付きの値も受け付けていたため、
/// 文字列の true / false も bool として扱う。
fn lenient_bool<'de, D>(deserializer: D) -> Result<Option<bool>, D::Error>
where
    D: Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum BoolOrString {
        Bool(bool),
        String(String),
    }

    match Option::<BoolOrString>::deserialize(deserializer)? {
        None => Ok(None),
        Some(BoolOrString::Bool(value)) => Ok(Some(value)),
        Some(BoolOrString::String(value)) => Ok(Some(value.trim().eq_ignore_ascii_case("true"))),
    }
}

struct CacheEntry {
    local_mtime: Option<SystemTime>,
    loaded_at: Instant,
    /// 読み込みを始めた時の `CACHE_GENERATION`。今の世代と違えば使わない
    generation: u64,
    result: Result<Loaded, String>,
}

/// キャッシュの世代。Settings 画面で保存したら進める (`invalidate_cache`)。キャッシュの
/// ロックはコマンドの実行中ずっと握られているので、ロックを取って捨てる方式だと、
/// コマンドが認証待ちで止まっている間は保存が返らなくなる。世代なら待たずに無効にできる。
static CACHE_GENERATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn current_generation() -> u64 {
    CACHE_GENERATION.load(std::sync::atomic::Ordering::SeqCst)
}

/// マージ済みの設定と、config_override_command の YAML が値を与えたキー。
/// キーは Settings 画面が読み取り専用にし、ローカルへ書かないために使う。
#[derive(Debug, Clone)]
struct Loaded {
    config: Arc<Config>,
    override_keys: Arc<Vec<String>>,
}

fn cache() -> &'static Mutex<Option<CacheEntry>> {
    static CACHE: OnceLock<Mutex<Option<CacheEntry>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(None))
}

fn config_path() -> Result<PathBuf, String> {
    let home_dir = dirs::home_dir().ok_or("Could not find home directory")?;
    Ok(home_dir.join(".config").join("textpad").join("config.yaml"))
}

fn local_mtime(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// マージ済みの設定を返す。
///
/// config_override_command は 1Password 等で数秒かかり Touch ID も要求するため、
/// 結果をキャッシュする。ローカルの config.yaml が更新されたら読み直すが、
/// コマンド側の取得元 (1Password 等) の変更はアプリを再起動するまで反映されない。
/// ロック中に他の呼び出しを待たせることで、コマンドの多重実行を防いでいる。
pub async fn load() -> Result<Arc<Config>, String> {
    load_cached().await.map(|loaded| loaded.config)
}

async fn load_cached() -> Result<Loaded, String> {
    let path = config_path()?;
    let mtime = local_mtime(&path);

    let mut cache = cache().lock().await;
    let generation = current_generation();
    if let Some(entry) = cache.as_ref() {
        if entry.local_mtime == mtime && entry.generation == generation {
            match &entry.result {
                Ok(config) => return Ok(config.clone()),
                Err(e) if entry.loaded_at.elapsed() < FAILURE_RETRY_INTERVAL => {
                    return Err(e.clone())
                }
                Err(_) => {}
            }
        }
    }

    let result = load_from_path(&path).await;
    *cache = Some(CacheEntry {
        local_mtime: mtime,
        loaded_at: Instant::now(),
        generation,
        result: result.clone(),
    });
    result
}

/// config_override_command を実行せず、ローカルの config.yaml だけを読む。
/// 起動時のエディタ設定用。コマンドを実行すると、起動のたびに 1Password の認証を
/// 待ってエディタが表示されず、失敗時にはローカルの値まで無視されてしまうため。
pub fn load_local() -> Result<Config, String> {
    load_local_from_path(&config_path()?)
}

fn load_local_from_path(path: &Path) -> Result<Config, String> {
    let mut doc = read_local_mapping(path)?;
    doc.remove(CONFIG_OVERRIDE_COMMAND_KEY);
    to_config(doc)
}

async fn load_from_path(path: &Path) -> Result<Loaded, String> {
    let mut doc = read_local_mapping(path)?;
    let mut override_keys = Vec::new();

    if let Some(command) = override_command(&doc)? {
        let yaml = run_override_command(&command).await?;
        let overrides = normalize_keys(parse_mapping(
            &yaml,
            &format!("the output of {CONFIG_OVERRIDE_COMMAND_KEY}"),
        )?);
        override_keys = crate::settings::override_key_paths(&overrides);
        // 取得 YAML 側に config_override_command があっても再帰取得はしない
        merge_mapping(&mut doc, &overrides);
    }
    doc.remove(CONFIG_OVERRIDE_COMMAND_KEY);
    Ok(Loaded {
        config: Arc::new(to_config(doc)?),
        override_keys: Arc::new(override_keys),
    })
}

/// キャッシュを無効にする。Settings 画面で保存した後に呼ぶ (mtime の比較だけに頼らない。
/// 同じ秒の書き換えを見落とすファイルシステムがあるため)。ロックは取らない
/// (`CACHE_GENERATION` を参照)。
fn invalidate_cache() {
    CACHE_GENERATION.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
}

/// Settings 画面 (CYBERNEURA-DEV-1301) に出す内容。秘密は含めない: API キー等は
/// 設定の有無だけ、override の値はキー名 (`overridden`) だけを返す。
#[derive(Debug, Serialize)]
pub struct SettingsView {
    pub config_path: String,
    /// ファイルを読めない間は false
    pub editable: bool,
    pub readonly_reason: Option<String>,
    /// 保存すると消えるコメントがファイルにあるか
    pub has_comments: bool,
    pub backup_path: String,
    pub backup_exists: bool,
    pub local: crate::settings::LocalSettings,
    /// config_override_command が値を与えるキー (フォームでは読み取り専用)
    pub overridden: Vec<String>,
    /// マージ済み設定を作れなかった理由 (override のコマンドの失敗等)
    pub override_error: Option<String>,
    /// config_override_command をまだ読み込んでいない (読み込み中) ので、
    /// override 由来になりうる項目をロックしている。フロントは「Load」ボタンを出す
    pub override_pending: bool,
}

/// Settings 画面が override 由来として扱うキーと、その状態。
struct OverrideState {
    keys: Vec<String>,
    /// マージ済み設定を作れなかった理由
    error: Option<String>,
    /// まだ読み込んでいない / 読み込み中で、どのキーが上書きされるか分からない
    pending: bool,
}

/// `wait` が false なら、config_override_command を実行も待機もしない。今のローカル
/// ファイルに対するキャッシュ済みの結果があればそれを使い、無ければ (未読み込み・
/// 読み込み中) どのキーが上書きされるか分からないので、ローカルにコマンドがある時は
/// コマンドとローカル専用の項目以外をロックする (`OVERRIDE_UNKNOWN_KEYS`)。
/// コマンドが認証待ちで止まっていても Settings をすぐ開けて、コマンド自体はもう一度
/// 走らせずに直せるようにするため。`wait` が true なら読み込む (「Load」を押した時だけ)。
async fn settings_override_state(path: &Path, wait: bool) -> OverrideState {
    let result: Option<Result<Loaded, String>> = if wait {
        // 明示的な再読み込み (Load / Retry)。前回の失敗のキャッシュ (60 秒) は待たない
        let failed = cache()
            .try_lock()
            .ok()
            .and_then(|cache| cache.as_ref().map(|entry| entry.result.is_err()))
            .unwrap_or(false);
        if failed {
            invalidate_cache();
        }
        Some(load_cached().await)
    } else {
        match cache().try_lock() {
            Ok(cache) => cache
                .as_ref()
                .filter(|entry| {
                    entry.local_mtime == local_mtime(path)
                        && entry.generation == current_generation()
                })
                .map(|entry| entry.result.clone()),
            // 読み込み中 (自動補完等がコマンドを待っている)
            Err(_) => None,
        }
    };
    let error = match result {
        Some(Ok(loaded)) => {
            return OverrideState {
                keys: loaded.override_keys.as_ref().clone(),
                error: None,
                pending: false,
            }
        }
        Some(Err(e)) => Some(e),
        None => None,
    };
    let has_command = read_local_mapping(path)
        .map(|doc| doc.contains_key(CONFIG_OVERRIDE_COMMAND_KEY))
        .unwrap_or(false);
    if !has_command {
        return OverrideState {
            keys: Vec::new(),
            error,
            pending: false,
        };
    }
    OverrideState {
        keys: crate::settings::OVERRIDE_UNKNOWN_KEYS
            .iter()
            .map(|k| k.to_string())
            .collect(),
        pending: error.is_none(),
        error,
    }
}

/// Settings 画面の表示内容をローカルファイルと (キャッシュ済みの) マージ済み設定から作る。
/// `load_override` が true の時だけ config_override_command を実行して待つ。
pub async fn settings_view(load_override: bool) -> Result<SettingsView, String> {
    let path = config_path()?;
    let state = settings_override_state(&path, load_override).await;
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("Failed to read {}: {}", path.display(), e)),
    };
    let target = crate::settings::resolve_write_target(&path).unwrap_or_else(|_| path.clone());
    let backup = crate::settings::backup_path_for(&target);
    let mut view = SettingsView {
        config_path: path.display().to_string(),
        editable: false,
        readonly_reason: None,
        has_comments: crate::settings::has_comments(&text),
        backup_exists: backup.exists(),
        backup_path: backup.display().to_string(),
        local: crate::settings::LocalSettings::default(),
        overridden: state.keys,
        override_error: state.error,
        override_pending: state.pending,
    };
    match crate::settings::parse_local(&text) {
        Ok(doc) => {
            view.local = crate::settings::read_local_settings(&doc);
            view.editable = true;
        }
        Err(e) => view.readonly_reason = Some(e),
    }
    Ok(view)
}

/// Settings 画面の変更をローカルの config.yaml へ保存する。書いたらキャッシュを捨て、
/// 次の呼び出しから新しい設定を使う。
pub async fn save_settings(
    patch: &crate::settings::SettingsPatch,
    allow_drop_comments: bool,
) -> Result<crate::settings::SaveOutcome, String> {
    // override の判定から保存・キャッシュの破棄までを 1 つの保存として直列化する。
    // 分かれていると、片方が config_override_command を変えた直後に、もう片方が古い
    // 判定のまま override 由来のキーを書けてしまう
    static SAVE_LOCK: Mutex<()> = Mutex::const_new(());
    let _save = SAVE_LOCK.lock().await;
    let path = config_path()?;
    // コマンドを実行も待機もしない (壊れたコマンドを直す保存で、そのコマンドを走らせない)
    let override_keys = settings_override_state(&path, false).await.keys;
    let outcome = crate::settings::save_patch(&path, patch, &override_keys, allow_drop_comments)?;
    if matches!(
        outcome,
        crate::settings::SaveOutcome::Saved { changed: true, .. }
    ) {
        invalidate_cache();
    }
    Ok(outcome)
}

/// Settings 画面で入力した (未保存でもよい) config_override_command を実行し、
/// 上書きする値の**件数だけ**を返す。値そのもの (たいてい秘密) は返さない。
pub async fn test_override_command(command: &str) -> Result<usize, String> {
    crate::settings::validate_command(command)?;
    let yaml = run_override_command(command.trim()).await?;
    let overrides = parse_mapping(
        &yaml,
        &format!("the output of {CONFIG_OVERRIDE_COMMAND_KEY}"),
    )?;
    Ok(crate::settings::override_key_paths(&normalize_keys(overrides)).len())
}

/// 設定ファイルのパス。無ければ空のファイルを 600 で作る (既定のエディタで開くため)。
pub fn ensure_config_file() -> Result<PathBuf, String> {
    let path = config_path()?;
    if !path.exists() {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)
                .map_err(|e| format!("Failed to create {}: {}", dir.display(), e))?;
        }
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        match options.open(&path) {
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(format!("Failed to create {}: {}", path.display(), e)),
        }
    }
    Ok(path)
}

/// ファイルが無ければ空の mapping を返す。
fn read_local_mapping(path: &Path) -> Result<serde_yaml::Mapping, String> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(serde_yaml::Mapping::new()),
        Err(e) => return Err(format!("Failed to read config file: {}", e)),
    };
    Ok(normalize_keys(parse_mapping(&text, &path.display().to_string())?))
}

fn to_config(doc: serde_yaml::Mapping) -> Result<Config, String> {
    serde_yaml::from_value(serde_yaml::Value::Mapping(doc))
        .map_err(|e| format!("Failed to parse config file: {}", e))
}

/// キーがあるのに文字列でない・空の場合はエラーにする。黙って無視すると、
/// オーバーライドが効かないままローカル設定で動いていることに気付けないため。
fn override_command(doc: &serde_yaml::Mapping) -> Result<Option<String>, String> {
    let Some(value) = doc.get(CONFIG_OVERRIDE_COMMAND_KEY) else {
        return Ok(None);
    };
    let command = value
        .as_str()
        .map(str::trim)
        .ok_or_else(|| format!("{CONFIG_OVERRIDE_COMMAND_KEY} must be a string"))?;
    if command.is_empty() {
        return Err(format!("{CONFIG_OVERRIDE_COMMAND_KEY} is empty"));
    }
    Ok(Some(command.to_string()))
}

fn parse_mapping(yaml_text: &str, source: &str) -> Result<serde_yaml::Mapping, String> {
    let doc: serde_yaml::Value = serde_yaml::from_str(yaml_text)
        .map_err(|e| format!("Failed to parse YAML from {source}: {e}"))?;
    match doc {
        serde_yaml::Value::Null => Ok(serde_yaml::Mapping::new()),
        serde_yaml::Value::Mapping(mapping) => Ok(mapping),
        _ => Err(format!("{source} is not a YAML mapping")),
    }
}

/// トップレベルのキーを小文字にする (旧形式の `ANTHROPIC_API_KEY` 等との互換)。
/// 同じ mapping に大文字と小文字の両方があれば、小文字 (正式な形式) を優先する。
/// マージ前に local / 取得 YAML の両方へ適用しておかないと、片方が大文字・
/// 片方が小文字の時に別キー扱いになり、取得 YAML 側が優先されない。
fn normalize_keys(doc: serde_yaml::Mapping) -> serde_yaml::Mapping {
    let mut normalized = serde_yaml::Mapping::new();
    let mut legacy = Vec::new();
    for (key, value) in doc {
        match key.as_str() {
            Some(k) if k != k.to_lowercase() => {
                legacy.push((serde_yaml::Value::String(k.to_lowercase()), value))
            }
            _ => {
                normalized.insert(key, value);
            }
        }
    }
    for (key, value) in legacy {
        if !normalized.contains_key(&key) {
            normalized.insert(key, value);
        }
    }
    normalized
}

/// over 側を優先して base へ再帰的にマージする。値がどちらもマッピングの時だけ
/// 中へ入り、スカラー・シーケンスは丸ごと置き換える。
fn merge_mapping(base: &mut serde_yaml::Mapping, over: &serde_yaml::Mapping) {
    for (key, over_value) in over {
        match (base.get_mut(key), over_value) {
            (Some(serde_yaml::Value::Mapping(base_map)), serde_yaml::Value::Mapping(over_map)) => {
                merge_mapping(base_map, over_map);
            }
            _ => {
                base.insert(key.clone(), over_value.clone());
            }
        }
    }
}

/// shlex で argv に分解し、シェルを介さず実行する。シェルメタ文字が解釈されない
/// 代わりに、パイプ・リダイレクト・変数展開は使えない。
///
/// エラーは IPC 経由でフロントに表示されるため、引数 (トークン等を含み得る) は載せず
/// プログラム名だけにする。stderr は認証失敗等の唯一の手掛かりなので、切り詰めて残す。
async fn run_override_command(command: &str) -> Result<String, String> {
    let argv = shlex::split(command).ok_or_else(|| {
        format!("Failed to parse {CONFIG_OVERRIDE_COMMAND_KEY} (unbalanced quotes?)")
    })?;
    if argv.is_empty() {
        return Err(format!("{CONFIG_OVERRIDE_COMMAND_KEY} is empty"));
    }
    let program = &argv[0];

    let output = tokio::time::timeout(
        Duration::from_secs(OVERRIDE_COMMAND_TIMEOUT_SECS),
        tokio::process::Command::new(&argv[0])
            .args(&argv[1..])
            // Finder / Dock から起動した GUI の PATH は最小構成で、Homebrew の op が見つからない
            .env("PATH", supplement_path(&std::env::var("PATH").unwrap_or_default()))
            // タイムアウト時に認証待ちの op を残さない
            .kill_on_drop(true)
            .output(),
    )
    .await
    .map_err(|_| {
        format!(
            "{CONFIG_OVERRIDE_COMMAND_KEY} timed out ({OVERRIDE_COMMAND_TIMEOUT_SECS}s): {program} \
             (it may be waiting for 1Password or another auth prompt)"
        )
    })?
    .map_err(|e| format!("Failed to run {CONFIG_OVERRIDE_COMMAND_KEY}: {program}: {e}"))?;

    if !output.status.success() {
        return Err(format!(
            "{CONFIG_OVERRIDE_COMMAND_KEY} exited with an error (code={:?}): {program}\nstderr: {}",
            output.status.code(),
            truncate_chars(String::from_utf8_lossy(&output.stderr).trim(), STDERR_MAX_CHARS)
        ));
    }

    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    if stdout.trim().is_empty() {
        return Err(format!("{CONFIG_OVERRIDE_COMMAND_KEY} produced no output: {program}"));
    }
    Ok(stdout)
}

fn truncate_chars(text: &str, max_chars: usize) -> String {
    match text.char_indices().nth(max_chars) {
        Some((index, _)) => format!("{}…", &text[..index]),
        None => text.to_string(),
    }
}

pub(crate) fn supplement_path(base: &str) -> String {
    let mut path = base.to_string();
    for extra in ["/opt/homebrew/bin", "/usr/local/bin"] {
        if !base.split(':').any(|p| p == extra) {
            if !path.is_empty() {
                path.push(':');
            }
            path.push_str(extra);
        }
    }
    path
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempConfig {
        dir: PathBuf,
        path: PathBuf,
    }

    impl TempConfig {
        fn new(name: &str, content: &str) -> Self {
            let dir = std::env::temp_dir().join(format!(
                "textpad-config-test-{}-{}",
                name,
                std::process::id()
            ));
            std::fs::create_dir_all(&dir).unwrap();
            let path = dir.join("config.yaml");
            std::fs::write(&path, content).unwrap();
            Self { dir, path }
        }
    }

    impl Drop for TempConfig {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    #[tokio::test]
    async fn test_local_only_config() {
        // Arrange
        let temp = TempConfig::new(
            "local-only",
            "anthropic_api_key: local-key\nllm_provider: gemini\nshow_invisibles: false\n",
        );

        // Act
        let config = load_from_path(&temp.path).await.unwrap().config;

        // Assert
        assert_eq!(config.anthropic_api_key.as_deref(), Some("local-key"));
        assert_eq!(config.llm_provider.as_deref(), Some("gemini"));
        assert_eq!(config.show_invisibles, Some(false));
        assert_eq!(config.auto_completion_enabled, None);
    }

    #[tokio::test]
    async fn test_missing_file_returns_default() {
        // Arrange
        let path = std::env::temp_dir().join("textpad-config-test-does-not-exist/config.yaml");

        // Act
        let config = load_from_path(&path).await.unwrap().config;

        // Assert
        assert!(config.anthropic_api_key.is_none());
        assert!(config.llm_provider.is_none());
    }

    #[tokio::test]
    async fn test_override_command_wins_and_keeps_other_local_keys() {
        // Arrange
        let temp = TempConfig::new(
            "override",
            "config_override_command: \"/usr/bin/printf 'anthropic_api_key: fetched-key\\\\nshow_invisibles: true\\\\n'\"\n\
             anthropic_api_key: local-key\n\
             show_invisibles: false\n\
             llm_provider: gemini\n",
        );

        // Act
        let loaded = load_from_path(&temp.path).await.unwrap();
        let config = loaded.config;

        // Assert
        assert_eq!(config.anthropic_api_key.as_deref(), Some("fetched-key"));
        assert_eq!(config.show_invisibles, Some(true));
        assert_eq!(config.llm_provider.as_deref(), Some("gemini"));
        // Settings 画面が読み取り専用にするキー (show_invisibles はローカルからしか読まないので除く)
        assert_eq!(loaded.override_keys.as_slice(), ["anthropic_api_key"]);
    }

    #[tokio::test]
    async fn test_override_command_in_fetched_yaml_is_not_run() {
        // Arrange: 取得 YAML 内のコマンドが実行されれば /usr/bin/false で失敗する
        let temp = TempConfig::new(
            "no-recursion",
            "config_override_command: \"/usr/bin/printf 'config_override_command: /usr/bin/false\\\\nd_ytyng_api_token: fetched\\\\n'\"\n",
        );

        // Act
        let config = load_from_path(&temp.path).await.unwrap().config;

        // Assert
        assert_eq!(config.d_ytyng_api_token.as_deref(), Some("fetched"));
    }

    #[tokio::test]
    async fn test_failing_override_command_is_an_error() {
        // Arrange
        let temp = TempConfig::new(
            "failing",
            "config_override_command: /usr/bin/false\nanthropic_api_key: local-key\n",
        );

        // Act
        let result = load_from_path(&temp.path).await;

        // Assert
        let error = result.unwrap_err();
        assert!(error.contains("exited with an error"), "{error}");
    }

    #[tokio::test]
    async fn test_empty_override_command_is_an_error() {
        // Arrange
        let temp = TempConfig::new("empty-command", "config_override_command: ''\n");

        // Act
        let result = load_from_path(&temp.path).await;

        // Assert
        assert!(result.unwrap_err().contains("is empty"));
    }

    #[tokio::test]
    async fn test_quoted_bool_strings_are_accepted() {
        // Arrange
        let temp = TempConfig::new(
            "quoted-bool",
            "auto_completion_enabled: \"false\"\nshow_invisibles: 'True'\n",
        );

        // Act
        let config = load_from_path(&temp.path).await.unwrap().config;

        // Assert
        assert_eq!(config.auto_completion_enabled, Some(false));
        assert_eq!(config.show_invisibles, Some(true));
    }

    #[tokio::test]
    async fn test_legacy_uppercase_keys_are_read() {
        // Arrange
        let temp = TempConfig::new(
            "legacy-uppercase",
            "ANTHROPIC_API_KEY: local-key\nLLM_PROVIDER: gemini\nSHOW_INVISIBLES: false\n",
        );

        // Act
        let config = load_from_path(&temp.path).await.unwrap().config;

        // Assert
        assert_eq!(config.anthropic_api_key.as_deref(), Some("local-key"));
        assert_eq!(config.llm_provider.as_deref(), Some("gemini"));
        assert_eq!(config.show_invisibles, Some(false));
    }

    #[tokio::test]
    async fn test_lowercase_key_wins_over_uppercase_in_same_file() {
        // Arrange: 大文字を後に書いても小文字が優先される
        let temp = TempConfig::new(
            "both-cases",
            "anthropic_api_key: lower-key\nANTHROPIC_API_KEY: upper-key\n",
        );

        // Act
        let config = load_from_path(&temp.path).await.unwrap().config;

        // Assert
        assert_eq!(config.anthropic_api_key.as_deref(), Some("lower-key"));
    }

    #[tokio::test]
    async fn test_fetched_lowercase_key_overrides_local_uppercase_key() {
        // Arrange
        let temp = TempConfig::new(
            "local-upper-fetched-lower",
            "config_override_command: \"/usr/bin/printf 'anthropic_api_key: fetched-key\\\\n'\"\n\
             ANTHROPIC_API_KEY: local-key\n",
        );

        // Act
        let config = load_from_path(&temp.path).await.unwrap().config;

        // Assert
        assert_eq!(config.anthropic_api_key.as_deref(), Some("fetched-key"));
    }

    #[tokio::test]
    async fn test_fetched_uppercase_key_overrides_local_lowercase_key() {
        // Arrange
        let temp = TempConfig::new(
            "local-lower-fetched-upper",
            "config_override_command: \"/usr/bin/printf 'ANTHROPIC_API_KEY: fetched-key\\\\n'\"\n\
             anthropic_api_key: local-key\n",
        );

        // Act
        let config = load_from_path(&temp.path).await.unwrap().config;

        // Assert
        assert_eq!(config.anthropic_api_key.as_deref(), Some("fetched-key"));
    }

    #[tokio::test]
    async fn test_legacy_uppercase_override_command_key_is_run() {
        // Arrange
        let temp = TempConfig::new(
            "legacy-override-key",
            "CONFIG_OVERRIDE_COMMAND: \"/usr/bin/printf 'd_ytyng_api_token: fetched\\\\n'\"\n",
        );

        // Act
        let config = load_from_path(&temp.path).await.unwrap().config;

        // Assert
        assert_eq!(config.d_ytyng_api_token.as_deref(), Some("fetched"));
    }

    #[tokio::test]
    async fn test_error_does_not_include_command_arguments() {
        // Arrange: 引数にトークンを含むコマンドが失敗する
        let temp = TempConfig::new(
            "redact-args",
            "config_override_command: /usr/bin/false --token=secret-token-value\n",
        );

        // Act
        let error = load_from_path(&temp.path).await.unwrap_err();

        // Assert
        assert!(error.contains("/usr/bin/false"), "{error}");
        assert!(!error.contains("secret-token-value"), "{error}");
    }

    #[test]
    fn test_truncate_chars_keeps_multibyte_boundary() {
        // Act
        let truncated = truncate_chars("あいうえお", 3);

        // Assert
        assert_eq!(truncated, "あいう…");
        assert_eq!(truncate_chars("abc", 3), "abc");
    }

    #[test]
    fn test_load_local_does_not_run_override_command() {
        // Arrange: コマンドが実行されれば /usr/bin/false で失敗する
        let temp = TempConfig::new(
            "local-no-command",
            "config_override_command: /usr/bin/false\nSHOW_INVISIBLES: false\n",
        );

        // Act
        let config = load_local_from_path(&temp.path).unwrap();

        // Assert
        assert_eq!(config.show_invisibles, Some(false));
    }

    #[test]
    fn test_supplement_path_does_not_duplicate() {
        // Act
        let path = supplement_path("/usr/bin:/opt/homebrew/bin");

        // Assert
        assert_eq!(path, "/usr/bin:/opt/homebrew/bin:/usr/local/bin");
    }
}
