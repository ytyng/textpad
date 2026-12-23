use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Cursor;
use regex::Regex;
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{Emitter, Manager};

mod config;
mod file_io;
mod settings;
mod speech_recognition;
mod summary;
mod update;

// 共通の HTTP クライアント（再利用可能）
static HTTP_CLIENT: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();

// Gemini TTS オーディオキャッシュ
static AUDIO_CACHE: std::sync::OnceLock<Mutex<HashMap<String, Vec<u8>>>> = std::sync::OnceLock::new();

// 外部ファイルオープンの pending state（frontend 初期化前に受け取ったファイルパスを保持）
static PENDING_EXTERNAL_FILE: std::sync::OnceLock<Mutex<Option<String>>> = std::sync::OnceLock::new();
static FRONTEND_READY: std::sync::OnceLock<AtomicBool> = std::sync::OnceLock::new();

fn get_pending_file() -> &'static Mutex<Option<String>> {
    PENDING_EXTERNAL_FILE.get_or_init(|| Mutex::new(None))
}

fn is_frontend_ready() -> &'static AtomicBool {
    FRONTEND_READY.get_or_init(|| AtomicBool::new(false))
}

fn get_http_client() -> &'static reqwest::Client {
    HTTP_CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(60))
            .build()
            .expect("Failed to create HTTP client")
    })
}

fn get_audio_cache() -> &'static Mutex<HashMap<String, Vec<u8>>> {
    AUDIO_CACHE.get_or_init(|| {
        Mutex::new(HashMap::new())
    })
}

#[derive(Serialize, Deserialize)]
struct MementoCreateRequest {
    title: String,
    content: String,
    format_type: String,
    group_id: u32,
}

#[derive(Serialize, Deserialize)]
struct MementoCreateResponse {
    id: u32,
    title: String,
    content: String,
    created_at: String,
    updated_at: String,
    user_id: u32,
    group_id: Option<u32>,
    ace_mode: String,
    format_type: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct GeminiRequest {
    contents: Vec<GeminiContent>,
    generation_config: Option<GeminiGenerationConfig>,
    system_instruction: Option<GeminiContent>,
}

#[derive(Serialize, Deserialize)]
struct GeminiContent {
    parts: Vec<GeminiPart>,
}

#[derive(Serialize, Deserialize)]
struct GeminiPart {
    text: String,
}

#[derive(Serialize, Deserialize)]
struct GeminiGenerationConfig {
    temperature: f32,
    max_output_tokens: u32,
}

#[derive(Serialize, Deserialize)]
struct GeminiResponse {
    candidates: Vec<GeminiCandidate>,
}

#[derive(Serialize, Deserialize)]
struct GeminiCandidate {
    content: GeminiContent,
}

// Anthropic API 用の構造体
#[derive(Serialize, Deserialize)]
struct AnthropicRequest {
    model: String,
    messages: Vec<AnthropicMessage>,
    max_tokens: u32,
    system: Option<String>,
    stream: bool,
    temperature: f32,
}

#[derive(Serialize, Deserialize)]
struct AnthropicMessage {
    role: String,
    content: String,
}

#[derive(Serialize, Deserialize)]
struct AnthropicResponse {
    content: Vec<AnthropicContentBlock>,
}

#[derive(Serialize, Deserialize)]
struct AnthropicContentBlock {
    #[serde(rename = "type")]
    content_type: String,
    text: Option<String>,
}

// ストリーミング用のイベント構造体
#[derive(Serialize, Deserialize)]
struct AnthropicStreamEvent {
    #[serde(rename = "type")]
    event_type: String,
    delta: Option<AnthropicDelta>,
}

#[derive(Serialize, Deserialize)]
struct AnthropicDelta {
    #[serde(rename = "type")]
    delta_type: Option<String>,
    text: Option<String>,
}

// 共通の Gemini API 呼び出し処理
async fn call_gemini_api(
    request_body: &GeminiRequest,
) -> Result<GeminiResponse, String> {
    let config = config::load().await?;
    let api_key = config.google_gemini_api_key.clone()
        .ok_or("google_gemini_api_key not found in config file")?;

    let client = get_http_client();
    let api_url = "https://generativelanguage.googleapis.com/v1beta/models/gemini-2.5-flash:generateContent";

    let response = client
        .post(api_url)
        .header("Content-Type", "application/json")
        .header("x-goog-api-key", api_key)
        .json(request_body)
        .send()
        .await
        .map_err(|e| {
            eprintln!("Gemini API network error: {}", e);
            format!("Network error: {}", e)
        })?;

    if !response.status().is_success() {
        let status = response.status();
        let error_text = response.text().await.unwrap_or_else(|_| "Unknown error".to_string());
        let error_msg = format!("Gemini API error {}: {}", status, error_text);
        eprintln!("{}", error_msg);
        return Err(error_msg);
    }

    let gemini_response: GeminiResponse = response
        .json()
        .await
        .map_err(|e| {
            let error_msg = format!("Failed to parse response: {}", e);
            eprintln!("{}", error_msg);
            error_msg
        })?;

    Ok(gemini_response)
}

// Learn more about Tauri commands at https://tauri.app/develop/calling-rust/
#[tauri::command]
fn greet(name: &str) -> String {
    format!("Hello, {}! You've been greeted from Rust!", name)
}

#[tauri::command]
async fn create_memento_note(
    title: String,
    content: String,
    format_type: Option<String>,
    group_id: Option<u32>,
) -> Result<MementoCreateResponse, String> {
    let config = config::load().await?;
    let api_token = config.d_ytyng_api_token.clone().filter(|t| !t.trim().is_empty()).ok_or(
        "API トークンが設定されていません。~/.config/textpad/config.yaml に d_ytyng_api_token を設定してください。",
    )?;

    let client = get_http_client();
    let api_url = "https://d.ytyng.com/api/notepad/notepad/";

    let request_body = MementoCreateRequest {
        title: title.trim().to_string(),
        content: content.trim().to_string(),
        format_type: format_type.unwrap_or_else(|| "markdown".to_string()),
        group_id: group_id.unwrap_or(47),
    };

    let response = client
        .post(api_url)
        .header("Authorization", format!("Token {}", api_token))
        .header("Content-Type", "application/json")
        .header("User-Agent", "textpad/1.0.0")
        .json(&request_body)
        .send()
        .await
        .map_err(|e| format!("Network error: {}", e))?;

    if !response.status().is_success() {
        let status = response.status();
        let error_text = response.text().await.unwrap_or_else(|_| "Unknown error".to_string());
        return Err(format!("API error {}: {}", status, error_text));
    }

    let note: MementoCreateResponse = response
        .json()
        .await
        .map_err(|e| format!("Failed to parse response: {}", e))?;

    Ok(note)
}

#[tauri::command]
async fn get_text_suggestion(
    text: String,
) -> Result<String, String> {
    let config = config::load().await?;
    let provider = config.llm_provider.as_deref().unwrap_or("anthropic");

    let system_instruction = "以下のテキストの続きを自然に書いてください。このテキストは、プログラミングの修正指示をAIエージェントに指示するためのものです。元のテキストは含めず、続きの部分のみを返してください。";

    match provider {
        "anthropic" => {
            query_anthropic_stream(
                text.trim().to_string(),
                100,
                0.7,
                Some(system_instruction.to_string()),
            )
            .await
        }
        "gemini" => {
            let request_body = GeminiRequest {
                contents: vec![GeminiContent {
                    parts: vec![GeminiPart {
                        text: text.trim().to_string(),
                    }],
                }],
                generation_config: Some(GeminiGenerationConfig {
                    temperature: 0.7,
                    max_output_tokens: 100,
                }),
                system_instruction: Some(GeminiContent {
                    parts: vec![GeminiPart {
                        text: system_instruction.to_string(),
                    }],
                }),
            };

            let gemini_response = call_gemini_api(&request_body).await?;

            if let Some(candidate) = gemini_response.candidates.first() {
                if let Some(part) = candidate.content.parts.first() {
                    Ok(part.text.trim().to_string())
                } else {
                    Err("No text found in response".to_string())
                }
            } else {
                Err("No candidates found in response".to_string())
            }
        }
        _ => Err(format!("Unknown LLM provider: {}", provider)),
    }
}

#[tauri::command]
async fn ask_llm(
    question: String,
) -> Result<String, String> {
    let _ai_edit = update::ai_edit();
    let config = config::load().await?;
    let provider = config.llm_provider.as_deref().unwrap_or("anthropic");

    let system_instruction = "以下の質問に日本語で丁寧に回答してください。";

    match provider {
        "anthropic" => {
            query_anthropic_stream(
                question.trim().to_string(),
                1000,
                0.7,
                Some(system_instruction.to_string()),
            )
            .await
        }
        "gemini" => {
            let request_body = GeminiRequest {
                contents: vec![GeminiContent {
                    parts: vec![GeminiPart {
                        text: question.trim().to_string(),
                    }],
                }],
                generation_config: Some(GeminiGenerationConfig {
                    temperature: 0.7,
                    max_output_tokens: 1000,
                }),
                system_instruction: Some(GeminiContent {
                    parts: vec![GeminiPart {
                        text: system_instruction.to_string(),
                    }],
                }),
            };

            let gemini_response = call_gemini_api(&request_body).await?;

            if let Some(candidate) = gemini_response.candidates.first() {
                if let Some(part) = candidate.content.parts.first() {
                    Ok(part.text.trim().to_string())
                } else {
                    Err("No text found in response".to_string())
                }
            } else {
                Err("No candidates found in response".to_string())
            }
        }
        _ => Err(format!("Unknown LLM provider: {}", provider)),
    }
}

#[tauri::command]
async fn translate_text(
    text: String,
) -> Result<String, String> {
    let _ai_edit = update::ai_edit();
    let config = config::load().await?;
    let provider = config.llm_provider.as_deref().unwrap_or("anthropic");

    // 日本語の文字が含まれているかチェック (簡易判定)
    let contains_japanese = text.chars().any(|c| {
        ('\u{3040}'..='\u{309F}').contains(&c) // ひらがな
            || ('\u{30A0}'..='\u{30FF}').contains(&c) // カタカナ
            || ('\u{4E00}'..='\u{9FFF}').contains(&c) // 漢字
    });

    let direction = if contains_japanese {
        "ja_to_en"
    } else {
        "en_to_ja"
    };

    match provider {
        "anthropic" => translate_text_anthropic(text.trim().to_string(), direction.to_string()).await,
        "gemini" => {
            let system_instruction = r#"- 入力された文章を、「改行2つ」(つまり「空行」)で区切って、文節としてください。
- 各文節を英語もしくは日本語に翻訳し、翻訳した文章をその文節と次の文節の間に入れてください。
- 日本語であれば英語に、英語であれば日本語に翻訳してください。

## 例

### 入力
```
# Section 1

TextPad は Tauri + SvelteKit で構築されたシンプルなテキストエディタアプリです。

このプロジェクトは、 memento との連携機能があるため、public にはしない。
```

### 出力

```
# Section 1

# セクション1

TextPad は Tauri + SvelteKit で構築されたシンプルなテキストエディタアプリです。

TextPad is a simple text editor app built with Tauri + SvelteKit.

このプロジェクトは、 memento との連携機能があるため、public にはしない。

This project will not be made public because it has integration functionality with memento.
```"#;

            let request_body = GeminiRequest {
                contents: vec![GeminiContent {
                    parts: vec![GeminiPart {
                        text: text.trim().to_string(),
                    }],
                }],
                generation_config: Some(GeminiGenerationConfig {
                    temperature: 0.3,
                    max_output_tokens: 4000,
                }),
                system_instruction: Some(GeminiContent {
                    parts: vec![GeminiPart {
                        text: system_instruction.to_string(),
                    }],
                }),
            };

            let gemini_response = call_gemini_api(&request_body).await?;

            if let Some(candidate) = gemini_response.candidates.first() {
                if let Some(part) = candidate.content.parts.first() {
                    Ok(part.text.trim().to_string())
                } else {
                    Err("No text found in response".to_string())
                }
            } else {
                Err("No candidates found in response".to_string())
            }
        }
        _ => Err(format!("Unknown LLM provider: {}", provider)),
    }
}

#[tauri::command]
async fn clean_text(
    text: String,
) -> Result<String, String> {
    let _ai_edit = update::ai_edit();
    let config = config::load().await?;
    let provider = config.llm_provider.as_deref().unwrap_or("anthropic");

    match provider {
        "anthropic" => clean_text_anthropic(text.trim().to_string()).await,
        "gemini" => {
            let system_instruction = "ユーザーの入力したテキストから、罫線や余分なインデント等を除去し、意味のある内容のみに修正してください。\n\n例えば、シェルスクリプトやSQLの場合は、そのまま対話シェルに貼り付けて実行できる状態にしてください。\n\n結果は、クリーンアップしたテキストのみを返してください。自然言語での返答は不要です。また、テキストを '```' で囲ってはいけません。";

            let request_body = GeminiRequest {
                contents: vec![GeminiContent {
                    parts: vec![GeminiPart {
                        text: text.trim().to_string(),
                    }],
                }],
                generation_config: Some(GeminiGenerationConfig {
                    temperature: 0.1,
                    max_output_tokens: 4000,
                }),
                system_instruction: Some(GeminiContent {
                    parts: vec![GeminiPart {
                        text: system_instruction.to_string(),
                    }],
                }),
            };

            let gemini_response = call_gemini_api(&request_body).await?;

            if let Some(candidate) = gemini_response.candidates.first() {
                if let Some(part) = candidate.content.parts.first() {
                    Ok(part.text.trim().to_string())
                } else {
                    Err("No text found in response".to_string())
                }
            } else {
                Err("No candidates found in response".to_string())
            }
        }
        _ => Err(format!("Unknown LLM provider: {}", provider)),
    }
}

// 言語判定関数
fn detect_language(text: &str) -> String {
    let text = text.trim();
    if text.is_empty() {
        return "unknown".to_string();
    }

    // 日本語文字（ひらがな、カタカナ、漢字）の正規表現
    let japanese_regex = Regex::new(r"[\u3040-\u309F\u30A0-\u30FF\u4E00-\u9FAF]").unwrap();

    // 日本語文字が含まれていれば日本語
    if japanese_regex.is_match(text) {
        "ja".to_string()
    } else {
        // それ以外は英語として扱う
        "en".to_string()
    }
}

// 文節に分割する関数
fn split_into_sections(text: &str) -> Vec<String> {
    text.split("\n\n")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

// 連続する同じ言語の文節をまとめる関数
fn group_sections_by_language(sections: Vec<String>) -> Vec<(String, String)> {
    let mut grouped = Vec::new();
    let mut current_lang = String::new();
    let mut current_text = String::new();

    for section in sections {
        let lang = detect_language(&section);

        if lang == current_lang && !current_lang.is_empty() {
            // 同じ言語なら追加
            if !current_text.is_empty() {
                current_text.push_str("\n\n");
            }
            current_text.push_str(&section);
        } else {
            // 言語が変わったら前のグループを保存
            if !current_text.is_empty() {
                grouped.push((current_lang.clone(), current_text.clone()));
            }
            current_lang = lang;
            current_text = section;
        }
    }

    // 最後のグループを追加
    if !current_text.is_empty() {
        grouped.push((current_lang, current_text));
    }

    grouped
}

#[tauri::command]
fn clear_audio_cache() -> Result<(), String> {
    let cache = get_audio_cache();
    match cache.lock() {
        Ok(mut cache_map) => {
            cache_map.clear();
            // デバッグビルド時のみログ出力
            #[cfg(debug_assertions)]
            println!("Audio cache cleared");
            Ok(())
        }
        Err(e) => {
            let error_msg = format!("Failed to clear audio cache: {}", e);
            eprintln!("{}", error_msg);
            Err(error_msg)
        }
    }
}

#[tauri::command]
async fn read_text_aloud(
    text: String,
) -> Result<Vec<(String, String)>, String> {
    // テキストを文節に分割
    let sections = split_into_sections(&text);

    // 言語ごとにグループ化
    let grouped_sections = group_sections_by_language(sections);

    Ok(grouped_sections)
}

#[tauri::command]
async fn open_clipboard_palette(content: String) -> Result<(), String> {
    use std::process::Command;
    use std::io::Write;

    let home_dir = dirs::home_dir().ok_or("Could not find home directory")?;
    let clipboard_palette_path = home_dir.join("home-files").join("bin").join("clipboard-palette");

    // clipboard-palette のパスが存在するかチェック
    if !clipboard_palette_path.exists() {
        return Err(format!("clipboard-palette not found at {:?}", clipboard_palette_path));
    }

    // プロセスを起動して標準入力にコンテンツを送信
    let mut child = Command::new(&clipboard_palette_path)
        .arg("--split-empty-line")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| format!("Failed to start clipboard-palette: {}", e))?;

    // 標準入力にコンテンツを書き込み
    if let Some(stdin) = child.stdin.as_mut() {
        stdin.write_all(content.as_bytes())
            .map_err(|e| format!("Failed to write to clipboard-palette stdin: {}", e))?;
    }

    // プロセスの完了を待機（別スレッドで実行）
    std::thread::spawn(move || {
        if let Err(e) = child.wait() {
            eprintln!("clipboard-palette process error: {}", e);
        }
    });

    Ok(())
}

#[tauri::command]
async fn generate_speech_gemini(
    text: String,
    voice: Option<String>,
) -> Result<(), String> {
    let text_trimmed = text.trim();

    // 言語を検出してプロンプトと音声を決定
    let detected_lang = detect_language(text_trimmed);
    let voice_name = voice.unwrap_or_else(|| {
        if detected_lang == "ja" {
            "Kore".to_string()      // 日本語デフォルト
        } else {
            "Zephyr".to_string()    // 英語デフォルト
        }
    });
    let speech_prompt = if detected_lang == "ja" {
        format!("以下の日本語テキストをゆっくりと明瞭に、聞き取りやすい速度で読み上げてください。一つ一つの言葉を丁寧に発音してください。\n\n{}", text_trimmed)
    } else {
        format!("Please read the following English text slowly and clearly at an easy-to-understand pace. Pronounce each word carefully.\n\n{}", text_trimmed)
    };

    // キャッシュキーを生成（プロンプト + 音声名）
    let cache_key = format!("{}:{}", speech_prompt, voice_name);

    // キャッシュから既存のオーディオデータを確認
    let cache = get_audio_cache();
    let cached_audio = {
        match cache.lock() {
            Ok(cache_map) => cache_map.get(&cache_key).cloned(),
            Err(e) => {
                eprintln!("Failed to access audio cache: {}", e);
                None
            }
        }
    };

    let wav_data = if let Some(cached_data) = cached_audio {
        println!("Using cached audio for: {}", text_trimmed);
        cached_data
    } else {
        println!("Generating new audio for: {}", text_trimmed);

        // 設定ファイルから API キーを取得
        let config = config::load().await?;
        let api_key = config.google_gemini_api_key.clone()
            .ok_or("google_gemini_api_key not found in config file")?;

        let client = get_http_client();
        let api_url = "https://generativelanguage.googleapis.com/v1beta/models/gemini-2.5-flash-preview-tts:generateContent";

        // Gemini TTS リクエストボディ
        let request_body = serde_json::json!({
            "contents": [{
                "role": "user",
                "parts": [{
                    "text": speech_prompt
                }]
            }],
            "generationConfig": {
                "responseModalities": ["AUDIO"],
                "speechConfig": {
                    "voiceConfig": {
                        "prebuiltVoiceConfig": {
                            "voiceName": voice_name
                        }
                    }
                }
            }
        });

        let response = client
            .post(api_url)
            .header("Content-Type", "application/json")
            .header("x-goog-api-key", api_key)
            .json(&request_body)
            .send()
            .await
            .map_err(|e| {
                eprintln!("Gemini TTS network error: {}", e);
                format!("Network error: {}", e)
            })?;

        if !response.status().is_success() {
            let status = response.status();
            let error_text = response.text().await.unwrap_or_else(|_| "Unknown error".to_string());
            let error_msg = format!("Gemini API error {}: {}", status, error_text);
            eprintln!("{}", error_msg);
            return Err(error_msg);
        }

        // レスポンスを JSON として解析
        let response_json: serde_json::Value = response
            .json()
            .await
            .map_err(|e| {
                let error_msg = format!("Failed to parse response: {}", e);
                eprintln!("{}", error_msg);
                error_msg
            })?;

        // 音声データを取得（base64エンコードされている）
        let audio_data = response_json
            .get("candidates")
            .and_then(|c| c.get(0))
            .and_then(|c| c.get("content"))
            .and_then(|c| c.get("parts"))
            .and_then(|p| p.get(0))
            .and_then(|p| p.get("inlineData"))
            .and_then(|i| i.get("data"))
            .and_then(|d| d.as_str())
            .ok_or("No audio data found in response")?;

        // Base64デコードして生のPCMデータを取得
        use base64::Engine;
        let pcm_bytes = base64::engine::general_purpose::STANDARD.decode(audio_data)
            .map_err(|e| format!("Failed to decode base64 audio data: {}", e))?;

        // PCMバイト列をi16サンプルに変換（リトルエンディアン）
        let mut pcm_samples = Vec::new();
        for chunk in pcm_bytes.chunks_exact(2) {
            let sample = i16::from_le_bytes([chunk[0], chunk[1]]);
            pcm_samples.push(sample);
        }

        // WAV スペックを設定（Gemini API は 24kHz、16-bit、モノラル）
        let spec = hound::WavSpec {
            channels: 1,          // モノラル
            sample_rate: 24000,   // 24kHz
            bits_per_sample: 16,  // 16-bit
            sample_format: hound::SampleFormat::Int,
        };

        // メモリ上でWAVファイルを作成
        let mut wav_buffer = Cursor::new(Vec::new());
        {
            let mut writer = hound::WavWriter::new(&mut wav_buffer, spec)
                .map_err(|e| format!("Failed to create WAV writer: {}", e))?;

            // PCMサンプルを書き込み
            for sample in pcm_samples {
                writer.write_sample(sample)
                    .map_err(|e| format!("Failed to write sample: {}", e))?;
            }

            // WAVファイルを完成させる
            writer.finalize()
                .map_err(|e| format!("Failed to finalize WAV file: {}", e))?;
        }

        // WAVデータを取得してキャッシュに保存
        let wav_data = wav_buffer.into_inner();

        // キャッシュに保存
        match cache.lock() {
            Ok(mut cache_map) => {
                cache_map.insert(cache_key, wav_data.clone());
                println!("Audio cached for: {}", text_trimmed);
            }
            Err(e) => {
                eprintln!("Failed to cache audio: {}", e);
            }
        }

        wav_data
    };

    // 別スレッドで音声を再生（非ブロッキング）
    std::thread::spawn(move || {
        // rodio で音声を再生
        use rodio::{Decoder, OutputStream, Sink};

        // 出力ストリームを作成
        let (_stream, stream_handle) = match OutputStream::try_default() {
            Ok(v) => v,
            Err(e) => {
                eprintln!("Failed to create audio output stream: {}", e);
                return;
            }
        };

        // シンクを作成
        let sink = match Sink::try_new(&stream_handle) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("Failed to create audio sink: {}", e);
                return;
            }
        };

        // WAVデータをデコードして再生
        let cursor = Cursor::new(wav_data);
        let source = match Decoder::new(cursor) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("Failed to decode WAV data: {}", e);
                return;
            }
        };

        sink.append(source);

        // 再生が完了するまで待つ
        sink.sleep_until_end();
    });

    // すぐに戻る（非ブロッキング）
    Ok(())
}

// Anthropic API を使ったストリーミング処理
async fn query_anthropic_stream(
    query: String,
    max_tokens: u32,
    temperature: f32,
    system_message: Option<String>,
) -> Result<String, String> {
    let config = config::load().await?;
    let api_key = config
        .anthropic_api_key.clone()
        .ok_or("anthropic_api_key not found in config.yaml")?;

    let request_body = AnthropicRequest {
        model: "claude-haiku-4-5".to_string(),
        messages: vec![AnthropicMessage {
            role: "user".to_string(),
            content: query,
        }],
        max_tokens,
        system: system_message,
        stream: true,
        temperature,
    };

    let client = get_http_client();
    let response = client
        .post("https://api.anthropic.com/v1/messages")
        .header("x-api-key", &api_key)
        .header("anthropic-version", "2023-06-01")
        .header("Content-Type", "application/json")
        .json(&request_body)
        .send()
        .await
        .map_err(|e| format!("Failed to send request to Anthropic API: {}", e))?;

    if !response.status().is_success() {
        let status = response.status();
        let error_text = response
            .text()
            .await
            .unwrap_or_else(|_| "Unknown error".to_string());
        return Err(format!(
            "Anthropic API request failed with status {}: {}",
            status, error_text
        ));
    }

    // ストリーミングレスポンスを処理
    use futures_util::StreamExt;
    let mut stream = response.bytes_stream();
    let mut result = String::new();
    let mut buffer = String::new();

    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| format!("Failed to read stream chunk: {}", e))?;
        let chunk_str = String::from_utf8_lossy(&chunk);
        buffer.push_str(&chunk_str);

        // SSE 形式のパース: "event: xxx\ndata: {json}\n\n"
        loop {
            if let Some(event_end) = buffer.find("\n\n") {
                let event_block = buffer[..event_end].to_string();
                buffer = buffer[event_end + 2..].to_string();

                // "data: " で始まる行を探す
                for line in event_block.lines() {
                    if let Some(data) = line.strip_prefix("data: ") {
                        // JSON パース
                        if let Ok(event) = serde_json::from_str::<AnthropicStreamEvent>(data) {
                            if event.event_type == "content_block_delta" {
                                if let Some(delta) = event.delta {
                                    if delta.delta_type.as_deref() == Some("text_delta") {
                                        if let Some(text) = delta.text {
                                            result.push_str(&text);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            } else {
                break;
            }
        }
    }

    if result.is_empty() {
        Err("No content received from Anthropic API".to_string())
    } else {
        Ok(result)
    }
}

// Anthropic API を使った翻訳 (非ストリーミング)
async fn translate_text_anthropic(text: String, direction: String) -> Result<String, String> {
    let config = config::load().await?;
    let api_key = config
        .anthropic_api_key.clone()
        .ok_or("anthropic_api_key not found in config.yaml")?;

    let system_message = if direction == "ja_to_en" {
        "日本語のテキストを英語に翻訳してください。元の文節構造を維持し、改行2つで区切られた各セクションをそれぞれ翻訳してください。"
    } else {
        "英語のテキストを日本語に翻訳してください。元の文節構造を維持し、改行2つで区切られた各セクションをそれぞれ翻訳してください。"
    };

    let request_body = AnthropicRequest {
        model: "claude-haiku-4-5".to_string(),
        messages: vec![AnthropicMessage {
            role: "user".to_string(),
            content: text,
        }],
        max_tokens: 4000,
        system: Some(system_message.to_string()),
        stream: false,
        temperature: 0.3,
    };

    let client = get_http_client();
    let response = client
        .post("https://api.anthropic.com/v1/messages")
        .header("x-api-key", &api_key)
        .header("anthropic-version", "2023-06-01")
        .header("Content-Type", "application/json")
        .json(&request_body)
        .send()
        .await
        .map_err(|e| format!("Failed to send request to Anthropic API: {}", e))?;

    if !response.status().is_success() {
        let status = response.status();
        let error_text = response
            .text()
            .await
            .unwrap_or_else(|_| "Unknown error".to_string());
        return Err(format!(
            "Anthropic API request failed with status {}: {}",
            status, error_text
        ));
    }

    let api_response: AnthropicResponse = response
        .json()
        .await
        .map_err(|e| format!("Failed to parse Anthropic API response: {}", e))?;

    // content から text を抽出
    let translated_text = api_response
        .content
        .iter()
        .filter_map(|block| block.text.clone())
        .collect::<Vec<String>>()
        .join("");

    if translated_text.is_empty() {
        Err("No translation content received from Anthropic API".to_string())
    } else {
        Ok(translated_text)
    }
}

// Anthropic API を使ったテキストクリーンアップ (非ストリーミング)
async fn clean_text_anthropic(text: String) -> Result<String, String> {
    let config = config::load().await?;
    let api_key = config
        .anthropic_api_key.clone()
        .ok_or("anthropic_api_key not found in config.yaml")?;

    let system_message = "以下の処理を行ってください:
1. 罫線 (─, │, ┌, ┐, └, ┘, ├, ┤, ┬, ┴, ┼ など) を削除
2. 余分なインデントを削除
3. シェルスクリプトや SQL のような構造化されたコードであれば、適切に整形
4. 元のテキストの意味や構造は可能な限り保持

処理後のテキストのみを返してください。説明は不要です。";

    let request_body = AnthropicRequest {
        model: "claude-haiku-4-5".to_string(),
        messages: vec![AnthropicMessage {
            role: "user".to_string(),
            content: text,
        }],
        max_tokens: 4000,
        system: Some(system_message.to_string()),
        stream: false,
        temperature: 0.1,
    };

    let client = get_http_client();
    let response = client
        .post("https://api.anthropic.com/v1/messages")
        .header("x-api-key", &api_key)
        .header("anthropic-version", "2023-06-01")
        .header("Content-Type", "application/json")
        .json(&request_body)
        .send()
        .await
        .map_err(|e| format!("Failed to send request to Anthropic API: {}", e))?;

    if !response.status().is_success() {
        let status = response.status();
        let error_text = response
            .text()
            .await
            .unwrap_or_else(|_| "Unknown error".to_string());
        return Err(format!(
            "Anthropic API request failed with status {}: {}",
            status, error_text
        ));
    }

    let api_response: AnthropicResponse = response
        .json()
        .await
        .map_err(|e| format!("Failed to parse Anthropic API response: {}", e))?;

    // content から text を抽出
    let cleaned_text = api_response
        .content
        .iter()
        .filter_map(|block| block.text.clone())
        .collect::<Vec<String>>()
        .join("");

    if cleaned_text.is_empty() {
        Err("No cleaned content received from Anthropic API".to_string())
    } else {
        Ok(cleaned_text)
    }
}


const MAX_EXTERNAL_FILE_SIZE: u64 = 10 * 1024 * 1024; // 10MB

#[tauri::command]
fn read_external_file(path: String) -> Result<String, String> {
    let file_path = std::path::Path::new(&path);

    if !file_path.exists() {
        return Err(format!("File not found: {}", path));
    }
    if !file_path.is_file() {
        return Err(format!("Not a file: {}", path));
    }

    let metadata = fs::metadata(file_path).map_err(|e| format!("Cannot read file metadata: {}", e))?;
    if metadata.len() > MAX_EXTERNAL_FILE_SIZE {
        return Err(format!("File too large: {} bytes (max {} bytes)", metadata.len(), MAX_EXTERNAL_FILE_SIZE));
    }

    // バイナリファイル検出: 先頭 8KB に null バイトがあればバイナリ
    let raw = fs::read(file_path).map_err(|e| format!("Cannot read file: {}", e))?;
    let check_len = raw.len().min(8192);
    if raw[..check_len].contains(&0u8) {
        return Err("Binary file detected".to_string());
    }

    String::from_utf8(raw).map_err(|_| "File is not valid UTF-8".to_string())
}

#[tauri::command]
fn save_external_file(path: String, content: String) -> Result<(), String> {
    let file_path = std::path::Path::new(&path);

    if !file_path.exists() {
        return Err(format!("File not found: {}", path));
    }
    if !file_path.is_file() {
        return Err(format!("Not a file: {}", path));
    }
    if content.len() as u64 > MAX_EXTERNAL_FILE_SIZE {
        return Err(format!("Content too large: {} bytes (max {} bytes)", content.len(), MAX_EXTERNAL_FILE_SIZE));
    }

    fs::write(file_path, &content).map_err(|e| format!("Cannot write file: {}", e))
}

#[tauri::command]
async fn save_history_file(
    file_name: String,
    content: String,
    expected_content: String,
) -> Result<(), String> {
    use std::ffi::OsStr;
    use std::path::Path;

    if !file_name.ends_with(".md")
        || Path::new(&file_name).file_name() != Some(OsStr::new(&file_name))
        || (cfg!(windows) && file_name.contains(':'))
    {
        return Err("Invalid saved file name".into());
    }

    let path = dirs::home_dir()
        .ok_or("Could not find home directory")?
        .join(".config/textpad/histories")
        .join(file_name);

    tauri::async_runtime::spawn_blocking(move || {
        let metadata = fs::symlink_metadata(&path).map_err(|err| err.to_string())?;
        if !metadata.is_file() {
            return Err("Saved file is not a regular file".into());
        }
        // rename が元ファイルの書き込み権限を迂回しないように、切り詰めずに開く。
        fs::OpenOptions::new()
            .write(true)
            .open(&path)
            .map_err(|err| err.to_string())?;
        file_io::write_atomically(
            &path,
            &content,
            Some(metadata.permissions()),
            Some(&expected_content),
        )
    })
    .await
    .map_err(|err| err.to_string())?
}

#[tauri::command]
fn finish_close(app: tauri::AppHandle, quit: bool) -> Result<(), String> {
    if quit {
        app.exit(0);
        return Ok(());
    }
    app.get_webview_window("main")
        .ok_or("Textpad window not found")?
        .destroy()
        .map_err(|err| err.to_string())
}

#[cfg(target_os = "macos")]
fn install_app_menu(app: &tauri::AppHandle) -> tauri::Result<()> {
    use tauri::menu::{Menu, MenuItem, MenuItemKind};

    let menu = Menu::default(app)?;
    if let Some(MenuItemKind::Submenu(application_menu)) = menu.items()?.first() {
        // Right below About, the first item of Tauri's default app menu
        application_menu.insert(&update::menu_item(app)?, 1)?;
        // Tauri の標準アプリメニューは末尾が Quit。標準の Quit は先にアプリを終了する。
        if let Some(MenuItemKind::Predefined(quit)) = application_menu.items()?.last() {
            let save_and_quit = MenuItem::with_id(
                app,
                "textpad-save-and-quit",
                quit.text()?,
                true,
                Some("CmdOrCtrl+Q"),
            )?;
            application_menu.remove(quit)?;
            application_menu.append(&save_and_quit)?;
        }
    }
    app.set_menu(menu)?;
    app.on_menu_event(|app, event| {
        if event.id() == update::MENU_ID {
            update::check(app);
            return;
        }
        if event.id() != "textpad-save-and-quit" {
            return;
        }
        if is_frontend_ready().load(Ordering::SeqCst) {
            if let Some(window) = app.get_webview_window("main") {
                if window.emit("textpad-quit-requested", ()).is_ok() {
                    return;
                }
            }
        }
        app.exit(0);
    });
    Ok(())
}

// フロントエンドには機密を含まない設定だけを渡す。
// エディタ起動を 1Password の認証待ちで止めないよう、config_override_command は適用しない
#[tauri::command]
fn get_frontend_config() -> Result<config::FrontendConfig, String> {
    let config = config::load_local()?;
    Ok(config::FrontendConfig::from(&config))
}

/// Settings 画面の表示内容 (CYBERNEURA-DEV-1301、settings.rs)。秘密は含まない。
/// `load_override` が true の時だけ config_override_command を実行して待つ
/// (既定ではキャッシュ済みの結果しか見ないので、コマンドが止まっていてもすぐ開ける)。
#[tauri::command]
async fn get_settings(load_override: Option<bool>) -> Result<config::SettingsView, String> {
    config::settings_view(load_override.unwrap_or(false)).await
}

/// Settings 画面の変更をローカルの config.yaml へ保存する。override 由来のキーは拒否する。
#[tauri::command]
async fn save_settings(
    patch: settings::SettingsPatch,
    allow_drop_comments: bool,
) -> Result<settings::SaveOutcome, String> {
    config::save_settings(&patch, allow_drop_comments).await
}

/// config_override_command を試しに実行し、上書きする値の件数だけを返す (値は返さない)。
#[tauri::command]
async fn test_config_override_command(command: String) -> Result<usize, String> {
    config::test_override_command(&command).await
}

/// 設定ファイルを既定のアプリで開く (Settings 画面の「Open config file」)。
#[tauri::command]
fn open_config_file() -> Result<(), String> {
    let path = config::ensure_config_file()?;
    tauri_plugin_opener::open_path(&path, None::<&str>)
        .map_err(|e| format!("Failed to open {}: {e}", path.display()))
}

/// 設定ファイルを Finder で表示する (Settings 画面の「Show in Finder」)。
#[tauri::command]
fn reveal_config_file() -> Result<(), String> {
    let path = config::ensure_config_file()?;
    tauri_plugin_opener::reveal_item_in_dir(&path)
        .map_err(|e| format!("Failed to reveal {}: {e}", path.display()))
}

// Frontend 初期化完了時に呼ばれ、pending のファイルパスがあれば返す
#[tauri::command]
fn take_pending_external_file() -> Option<String> {
    is_frontend_ready().store(true, Ordering::Relaxed);
    match get_pending_file().lock() {
        Ok(mut guard) => guard.take(),
        Err(poisoned) => poisoned.into_inner().take(),
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_http::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            greet,
            get_settings,
            save_settings,
            test_config_override_command,
            open_config_file,
            reveal_config_file,
            create_memento_note,
            get_text_suggestion,
            ask_llm,
            translate_text,
            clean_text,
            read_text_aloud,
            generate_speech_gemini,
            clear_audio_cache,
            open_clipboard_palette,
            read_external_file,
            save_external_file,
            save_history_file,
            finish_close,
            update::finish_update_restart,
            take_pending_external_file,
            get_frontend_config,
            summary::get_history_summaries,
            summary::generate_history_summary,
            speech_recognition::start_speech_recognition,
            speech_recognition::stop_speech_recognition,
            speech_recognition::is_speech_recognition_active
        ])
        .setup(|app| {
            #[cfg(target_os = "macos")]
            install_app_menu(app.handle())?;

            speech_recognition::init_speech_recognizer();
            speech_recognition::set_app_handle_for_speech(app.handle().clone());

            // CLI 引数でファイルパスが渡された場合、pending state に格納
            let args: Vec<String> = std::env::args().collect();
            if let Some(file_path) = args.iter().skip(1).find(|arg| {
                let p = std::path::Path::new(arg);
                p.exists() && p.is_file()
            }) {
                match get_pending_file().lock() {
                    Ok(mut guard) => *guard = Some(file_path.clone()),
                    Err(poisoned) => *poisoned.into_inner() = Some(file_path.clone()),
                }
            }

            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    #[allow(unused_variables)]
    app.run(|app_handle, event| {
        // macOS: Finder の「このアプリケーションで開く」や Dock ドロップ
        // RunEvent::Opened は macOS / iOS にしか無いので、他の OS でも check が通るよう cfg で囲う
        #[cfg(any(target_os = "macos", target_os = "ios"))]
        if let tauri::RunEvent::Opened { urls } = &event {
            for url in urls {
                if let Ok(path) = url.to_file_path() {
                    if let Some(path_str) = path.to_str() {
                        if is_frontend_ready().load(Ordering::Relaxed) {
                            let _ = app_handle.emit("open-external-file", path_str);
                        } else {
                            // Frontend 未初期化 — pending state に格納して後で取得させる
                            // シングルドキュメントエディタのため、複数 URL の場合は最後の1件のみ保持
                            match get_pending_file().lock() {
                                Ok(mut guard) => *guard = Some(path_str.to_string()),
                                Err(poisoned) => *poisoned.into_inner() = Some(path_str.to_string()),
                            }
                        }
                    }
                }
            }
        }
    });
}
