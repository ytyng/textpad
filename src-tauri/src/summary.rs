//! History (`~/.config/textpad/histories/*.md`) の各ファイルに付ける短い要約。
//!
//! ファイル名は UUID7 で中身が分からないため、先頭 30KB を LLM で 30 文字程度に要約し、
//! `~/.config/textpad/history-summaries.json` にファイル名 → 要約の表として保存する。
//!
//! 生成は呼び出し元を待たせない。コマンドはすぐに返り、生成が済んだものから
//! `history-summary-generated` イベントでフロントに通知する。
//!
//! 要約の生成元は次の順に試す:
//! 1. macOS 27 以降の `fm` コマンド (オンデバイスの Apple Foundation Models。無料・キー不要)
//! 2. OpenAI (`openai_api_key` がある場合)
//!
//! 過去のメモも含めて本文を外部へ送ることになるため、クラウドの生成元は要約用に
//! 明示的に設定する `openai_api_key` だけにしている。補完用の `anthropic_api_key` が
//! あるだけでは送らない。

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Read;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use tauri::Emitter;
use tokio::io::AsyncWriteExt;

use crate::config;

pub const SUMMARY_EVENT: &str = "history-summary-generated";

/// 要約に使うファイル先頭の長さ。
const SOURCE_MAX_BYTES: usize = 30 * 1024;

/// fm のコンテキストは指示・入力・出力の合計で 4,096 トークンしかない。
/// 日本語は 1 文字 1 トークン以上になり得るので、30KB は渡せない。文字数で切り詰める。
const FM_SOURCE_MAX_CHARS: usize = 2000;

/// 画面に出す要約の上限。モデルが指示より長く返しても一覧が崩れないようにする。
const SUMMARY_MAX_CHARS: usize = 40;

const FM_TIMEOUT: Duration = Duration::from_secs(60);

/// 初回に履歴 200 件を一度に開いても API / fm を叩きすぎないよう、同時生成数を絞る。
const MAX_CONCURRENT_GENERATIONS: usize = 2;

const OPENAI_MODEL: &str = "gpt-6-luna";

const INSTRUCTIONS: &str =
    "入力されたテキストの内容を、日本語で30文字程度の短い見出しに要約してください。\
見出しの文字列だけを1行で返してください。前置き・引用符・句点は不要です。";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SummaryEntry {
    pub summary: String,
    /// 生成元 (fm / openai)。モデルを見直す時の手掛かり。
    pub source: String,
}

#[derive(Debug, Clone, Serialize)]
struct SummaryEvent {
    file_name: String,
    summary: String,
}

/// 生成中のファイル名。同じファイルの生成を重複させない。
fn in_flight() -> &'static Mutex<HashSet<String>> {
    static IN_FLIGHT: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    IN_FLIGHT.get_or_init(|| Mutex::new(HashSet::new()))
}

/// このセッションで生成に失敗したファイル名。History を開くたびに同じ失敗を
/// 繰り返さないよう、アプリを再起動するまで再試行しない。
fn failed() -> &'static Mutex<HashSet<String>> {
    static FAILED: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    FAILED.get_or_init(|| Mutex::new(HashSet::new()))
}

fn generation_slots() -> &'static tokio::sync::Semaphore {
    static SLOTS: OnceLock<tokio::sync::Semaphore> = OnceLock::new();
    SLOTS.get_or_init(|| tokio::sync::Semaphore::new(MAX_CONCURRENT_GENERATIONS))
}

/// 要約表の読み書きの排他。生成が並行して終わっても書き込みを取りこぼさない。
fn store_lock() -> &'static tokio::sync::Mutex<()> {
    static LOCK: OnceLock<tokio::sync::Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| tokio::sync::Mutex::new(()))
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn textpad_dir() -> Result<PathBuf, String> {
    let home_dir = dirs::home_dir().ok_or("Could not find home directory")?;
    Ok(home_dir.join(".config").join("textpad"))
}

fn store_path() -> Result<PathBuf, String> {
    Ok(textpad_dir()?.join("history-summaries.json"))
}

/// フロントから渡されるファイル名を histories 直下の .md に限定する。
fn is_valid_history_file_name(file_name: &str) -> bool {
    file_name.ends_with(".md")
        && !file_name.starts_with('.')
        && !file_name.contains(['/', '\\'])
        && file_name.len() <= 255
}

fn read_store() -> BTreeMap<String, SummaryEntry> {
    let Ok(path) = store_path() else {
        return BTreeMap::new();
    };
    match std::fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str(&text).unwrap_or_else(|e| {
            eprintln!("Ignoring broken {}: {}", path.display(), e);
            BTreeMap::new()
        }),
        Err(_) => BTreeMap::new(),
    }
}

/// 一時ファイルに書いてから rename し、書き込み途中で落ちても表を壊さない。
async fn save_entry(file_name: &str, entry: SummaryEntry) -> Result<(), String> {
    let _guard = store_lock().lock().await;
    let path = store_path()?;
    let mut store = read_store();
    store.insert(file_name.to_string(), entry);
    let json = serde_json::to_string_pretty(&store).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, json).map_err(|e| format!("Cannot write {}: {}", tmp.display(), e))?;
    std::fs::rename(&tmp, &path).map_err(|e| format!("Cannot write {}: {}", path.display(), e))
}

/// 先頭 `max_bytes` を読み、途中で切れた UTF-8 の末尾は捨てる。
fn read_head(path: &std::path::Path, max_bytes: usize) -> Result<String, String> {
    let file = std::fs::File::open(path).map_err(|e| format!("Cannot open file: {}", e))?;
    let mut buf = Vec::with_capacity(max_bytes);
    file.take(max_bytes as u64)
        .read_to_end(&mut buf)
        .map_err(|e| format!("Cannot read file: {}", e))?;
    Ok(decode_utf8_prefix(&buf))
}

fn decode_utf8_prefix(buf: &[u8]) -> String {
    match std::str::from_utf8(buf) {
        Ok(text) => text.to_string(),
        // 末尾の切れた 1 文字だけなら error_len() が None。途中の不正バイトは置換文字にする
        Err(e) if e.error_len().is_none() => {
            String::from_utf8_lossy(&buf[..e.valid_up_to()]).into_owned()
        }
        Err(_) => String::from_utf8_lossy(buf).into_owned(),
    }
}

fn truncate_chars(text: &str, max_chars: usize) -> &str {
    match text.char_indices().nth(max_chars) {
        Some((index, _)) => &text[..index],
        None => text,
    }
}

/// モデルの出力を一覧に出せる 1 行にする。
fn clean_summary(raw: &str) -> Option<String> {
    let line = raw.lines().map(str::trim).find(|l| !l.is_empty())?;
    // 「…」。 のように句点が括弧の外に付くこともあるので、括弧の前後で句点を落とす
    let line = line
        .trim_start_matches(['#', '*', '-', ' '])
        .trim_end_matches('。')
        .trim_matches(['"', '\'', '「', '」', '『', '』', '`', '*'])
        .trim_end_matches('。')
        .trim();
    if line.is_empty() {
        return None;
    }
    let truncated = truncate_chars(line, SUMMARY_MAX_CHARS);
    if truncated.len() < line.len() {
        Some(format!("{}…", truncated))
    } else {
        Some(line.to_string())
    }
}

/// `fm respond` を呼ぶ。Swift の FoundationModels を直接呼ぶには Swift のブリッジが要るため、
/// シェルを経由せずに fm を直接起動する。テキストは標準入力で渡す
/// (位置引数のプロンプトと標準入力を併用すると、fm は標準入力を黙って捨てる)。
async fn summarize_with_fm(text: &str) -> Result<String, String> {
    let input = truncate_chars(text, FM_SOURCE_MAX_CHARS);
    let mut child = tokio::process::Command::new("fm")
        .args(["respond", "--no-stream", "--instructions", INSTRUCTIONS])
        // Finder から起動した GUI の PATH は最小構成なので補う (fm 自体は /usr/bin にある)
        .env(
            "PATH",
            config::supplement_path(&std::env::var("PATH").unwrap_or_default()),
        )
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| format!("fm is not available: {}", e))?;

    let mut stdin = child.stdin.take().ok_or("fm: stdin is not available")?;
    stdin
        .write_all(input.as_bytes())
        .await
        .map_err(|e| format!("fm: failed to write stdin: {}", e))?;
    drop(stdin);

    let output = tokio::time::timeout(FM_TIMEOUT, child.wait_with_output())
        .await
        .map_err(|_| "fm timed out".to_string())?
        .map_err(|e| format!("fm failed: {}", e))?;

    // ライセンス未承諾 (exit 69) やモデル未ダウンロードはここで落ちて次の生成元へ回る
    if !output.status.success() {
        return Err(format!(
            "fm exited with {:?}: {}",
            output.status.code(),
            truncate_chars(String::from_utf8_lossy(&output.stderr).trim(), 300)
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

#[derive(Serialize)]
struct OpenAiRequest<'a> {
    model: &'a str,
    messages: Vec<OpenAiMessage<'a>>,
    max_completion_tokens: u32,
    reasoning_effort: &'a str,
}

#[derive(Serialize)]
struct OpenAiMessage<'a> {
    role: &'a str,
    content: &'a str,
}

#[derive(Deserialize)]
struct OpenAiResponse {
    choices: Vec<OpenAiChoice>,
}

#[derive(Deserialize)]
struct OpenAiChoice {
    message: OpenAiResponseMessage,
}

#[derive(Deserialize)]
struct OpenAiResponseMessage {
    content: Option<String>,
}

async fn summarize_with_openai(api_key: &str, text: &str) -> Result<String, String> {
    let request = OpenAiRequest {
        model: OPENAI_MODEL,
        messages: vec![
            OpenAiMessage {
                role: "developer",
                content: INSTRUCTIONS,
            },
            OpenAiMessage {
                role: "user",
                content: text,
            },
        ],
        max_completion_tokens: 200,
        // 見出しを作るだけなので推論は要らない。none でないと推論が出力枠を使い切り得る
        reasoning_effort: "none",
    };

    let response = crate::get_http_client()
        .post("https://api.openai.com/v1/chat/completions")
        .bearer_auth(api_key)
        .json(&request)
        .send()
        .await
        .map_err(|e| format!("OpenAI network error: {}", e))?;
    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        return Err(format!(
            "OpenAI API error {}: {}",
            status,
            truncate_chars(&body, 300)
        ));
    }
    let body: OpenAiResponse = response
        .json()
        .await
        .map_err(|e| format!("Failed to parse OpenAI response: {}", e))?;
    body.choices
        .into_iter()
        .find_map(|c| c.message.content)
        .ok_or_else(|| "OpenAI returned no content".to_string())
}

/// 生成元を順に試し、最初に使える要約を返す。
async fn summarize(text: &str) -> Result<SummaryEntry, String> {
    let mut errors = Vec::new();

    match summarize_with_fm(text).await {
        Ok(raw) => match clean_summary(&raw) {
            Some(summary) => {
                return Ok(SummaryEntry {
                    summary,
                    source: "fm".to_string(),
                })
            }
            None => errors.push("fm returned an empty summary".to_string()),
        },
        Err(e) => errors.push(e),
    }

    // fm で済めば API キー (config_override_command の 1Password 等) に触れずに済む
    let config = config::load()
        .await
        .map_err(|e| format!("{} / {}", errors.join(" / "), e))?;

    if let Some(key) = config.openai_api_key.as_deref().filter(|k| !k.is_empty()) {
        match summarize_with_openai(key, text).await {
            Ok(raw) => {
                if let Some(summary) = clean_summary(&raw) {
                    return Ok(SummaryEntry {
                        summary,
                        source: "openai".to_string(),
                    });
                }
                errors.push("OpenAI returned an empty summary".to_string());
            }
            Err(e) => errors.push(e),
        }
    }

    Err(errors.join(" / "))
}

async fn generate(app: &tauri::AppHandle, file_name: &str) -> Result<(), String> {
    let _permit = generation_slots()
        .acquire()
        .await
        .map_err(|e| e.to_string())?;

    let path = textpad_dir()?.join("histories").join(file_name);
    let text = read_head(&path, SOURCE_MAX_BYTES)?;
    if text.trim().is_empty() {
        return Err("empty file".to_string());
    }

    let entry = summarize(&text).await?;
    let summary = entry.summary.clone();
    save_entry(file_name, entry).await?;
    let _ = app.emit(
        SUMMARY_EVENT,
        SummaryEvent {
            file_name: file_name.to_string(),
            summary,
        },
    );
    Ok(())
}

/// 要約の生成をバックグラウンドで始める。生成中・失敗済みなら何もしない。
fn spawn_generation(app: tauri::AppHandle, file_name: String) {
    if lock(failed()).contains(&file_name) || !lock(in_flight()).insert(file_name.clone()) {
        return;
    }
    tauri::async_runtime::spawn(async move {
        if let Err(e) = generate(&app, &file_name).await {
            eprintln!("Failed to summarize {}: {}", file_name, e);
            lock(failed()).insert(file_name.clone());
        }
        lock(in_flight()).remove(&file_name);
    });
}

/// 保存済みの要約を返し、まだ無いものは生成を始める (完了はイベントで通知)。
#[tauri::command]
pub fn get_history_summaries(
    app: tauri::AppHandle,
    file_names: Vec<String>,
) -> HashMap<String, String> {
    let store = read_store();
    let mut result = HashMap::new();
    for file_name in file_names {
        if !is_valid_history_file_name(&file_name) {
            continue;
        }
        match store.get(&file_name) {
            Some(entry) => {
                result.insert(file_name, entry.summary.clone());
            }
            None => spawn_generation(app.clone(), file_name),
        }
    }
    result
}

/// 履歴の保存直後に呼ぶ。待たずに返る。
#[tauri::command]
pub fn generate_history_summary(app: tauri::AppHandle, file_name: String) -> Result<(), String> {
    if !is_valid_history_file_name(&file_name) {
        return Err(format!("Invalid history file name: {}", file_name));
    }
    spawn_generation(app, file_name);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_valid_history_file_name() {
        assert!(is_valid_history_file_name(
            "01a07498-8727-7af0-bdd8-4c26bf324045.md"
        ));
        assert!(!is_valid_history_file_name("../config.yaml"));
        assert!(!is_valid_history_file_name("../../.ssh/id.md"));
        assert!(!is_valid_history_file_name("a\\b.md"));
        assert!(!is_valid_history_file_name(".hidden.md"));
        assert!(!is_valid_history_file_name("note.txt"));
    }

    #[test]
    fn test_decode_utf8_prefix_drops_cut_char() {
        // "あい" の 2 文字目を途中で切る
        let bytes = "あい".as_bytes();
        assert_eq!(decode_utf8_prefix(&bytes[..4]), "あ");
        assert_eq!(decode_utf8_prefix(bytes), "あい");
    }

    #[test]
    fn test_clean_summary() {
        assert_eq!(
            clean_summary("\n「York と Amedeo の設定」。\n補足").as_deref(),
            Some("York と Amedeo の設定")
        );
        assert_eq!(clean_summary("## 見出し").as_deref(), Some("見出し"));
        assert_eq!(clean_summary("  \n "), None);
        let long = "あ".repeat(50);
        assert_eq!(
            clean_summary(&long).unwrap(),
            format!("{}…", "あ".repeat(SUMMARY_MAX_CHARS))
        );
    }

    #[test]
    fn test_truncate_chars() {
        assert_eq!(truncate_chars("あいう", 2), "あい");
        assert_eq!(truncate_chars("ab", 5), "ab");
    }
}
