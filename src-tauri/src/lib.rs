use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::io::Cursor;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use tauri::{Emitter, Manager};

mod app_info;
mod config;
mod file_io;
#[cfg(target_os = "macos")]
mod quit;
mod settings;
mod speech_recognition;
mod summary;
mod update;

// Reusable HTTP client.
static HTTP_CLIENT: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();

// Gemini TTS audio cache.
static AUDIO_CACHE: std::sync::OnceLock<Mutex<HashMap<String, Vec<u8>>>> =
    std::sync::OnceLock::new();

// Hold external file paths until the frontend is ready.
static PENDING_EXTERNAL_FILE: std::sync::OnceLock<Mutex<Option<String>>> =
    std::sync::OnceLock::new();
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
    AUDIO_CACHE.get_or_init(|| Mutex::new(HashMap::new()))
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

// Anthropic API request types.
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

// Streaming event types.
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

// Shared Gemini API request.
async fn call_gemini_api(request_body: &GeminiRequest) -> Result<GeminiResponse, String> {
    let config = config::load().await?;
    let api_key = config
        .google_gemini_api_key
        .clone()
        .ok_or("google_gemini_api_key not found in config file")?;

    let client = get_http_client();
    let api_url =
        "https://generativelanguage.googleapis.com/v1beta/models/gemini-2.5-flash:generateContent";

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
        let error_text = response
            .text()
            .await
            .unwrap_or_else(|_| "Unknown error".to_string());
        let error_msg = format!("Gemini API error {}: {}", status, error_text);
        eprintln!("{}", error_msg);
        return Err(error_msg);
    }

    let gemini_response: GeminiResponse = response.json().await.map_err(|e| {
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
    let api_token = config
        .d_ytyng_api_token
        .clone()
        .filter(|t| !t.trim().is_empty())
        .ok_or(
            "API token is not configured. Set d_ytyng_api_token in ~/.config/textpad/config.yaml.",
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
        let error_text = response
            .text()
            .await
            .unwrap_or_else(|_| "Unknown error".to_string());
        return Err(format!("API error {}: {}", status, error_text));
    }

    let note: MementoCreateResponse = response
        .json()
        .await
        .map_err(|e| format!("Failed to parse response: {}", e))?;

    Ok(note)
}

#[tauri::command]
async fn get_text_suggestion(text: String) -> Result<String, String> {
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
async fn ask_llm(question: String) -> Result<String, String> {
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
async fn translate_text(text: String) -> Result<String, String> {
    let _ai_edit = update::ai_edit();
    let config = config::load().await?;
    let provider = config.llm_provider.as_deref().unwrap_or("anthropic");

    // Detect Japanese characters.
    let contains_japanese = text.chars().any(|c| {
        ('\u{3040}'..='\u{309F}').contains(&c) // hiragana
            || ('\u{30A0}'..='\u{30FF}').contains(&c) // katakana
            || ('\u{4E00}'..='\u{9FFF}').contains(&c) // kanji
    });

    let direction = if contains_japanese {
        "ja_to_en"
    } else {
        "en_to_ja"
    };

    match provider {
        "anthropic" => {
            translate_text_anthropic(text.trim().to_string(), direction.to_string()).await
        }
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
async fn clean_text(text: String) -> Result<String, String> {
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

// Detect the text language.
fn detect_language(text: &str) -> String {
    let text = text.trim();
    if text.is_empty() {
        return "unknown".to_string();
    }

    // Match Japanese scripts.
    let japanese_regex = Regex::new(r"[\u3040-\u309F\u30A0-\u30FF\u4E00-\u9FAF]").unwrap();

    // Use Japanese when any Japanese character is present.
    if japanese_regex.is_match(text) {
        "ja".to_string()
    } else {
        // Otherwise use English.
        "en".to_string()
    }
}

// Split into paragraphs.
fn split_into_sections(text: &str) -> Vec<String> {
    text.split("\n\n")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

// Group consecutive paragraphs with the same language.
fn group_sections_by_language(sections: Vec<String>) -> Vec<(String, String)> {
    let mut grouped = Vec::new();
    let mut current_lang = String::new();
    let mut current_text = String::new();

    for section in sections {
        let lang = detect_language(&section);

        if lang == current_lang && !current_lang.is_empty() {
            // Append paragraphs of the same language.
            if !current_text.is_empty() {
                current_text.push_str("\n\n");
            }
            current_text.push_str(&section);
        } else {
            // Save the preceding group on language changes.
            if !current_text.is_empty() {
                grouped.push((current_lang.clone(), current_text.clone()));
            }
            current_lang = lang;
            current_text = section;
        }
    }

    // Append the final group.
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
            // Log only in debug builds.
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
async fn read_text_aloud(text: String) -> Result<Vec<(String, String)>, String> {
    // Split the text into paragraphs.
    let sections = split_into_sections(&text);

    // Group by language.
    let grouped_sections = group_sections_by_language(sections);

    Ok(grouped_sections)
}

#[tauri::command]
async fn open_clipboard_palette(content: String) -> Result<(), String> {
    use std::io::Write;
    use std::process::Command;

    let home_dir = dirs::home_dir().ok_or("Could not find home directory")?;
    let clipboard_palette_path = home_dir
        .join("home-files")
        .join("bin")
        .join("clipboard-palette");

    // Check the clipboard-palette executable.
    if !clipboard_palette_path.exists() {
        return Err(format!(
            "clipboard-palette not found at {:?}",
            clipboard_palette_path
        ));
    }

    // Start the process with piped input.
    let mut child = Command::new(&clipboard_palette_path)
        .arg("--split-empty-line")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| format!("Failed to start clipboard-palette: {}", e))?;

    // Write content to standard input.
    if let Some(stdin) = child.stdin.as_mut() {
        stdin
            .write_all(content.as_bytes())
            .map_err(|e| format!("Failed to write to clipboard-palette stdin: {}", e))?;
    }

    // Wait on another thread.
    std::thread::spawn(move || {
        if let Err(e) = child.wait() {
            eprintln!("clipboard-palette process error: {}", e);
        }
    });

    Ok(())
}

#[tauri::command]
async fn generate_speech_gemini(text: String, voice: Option<String>) -> Result<(), String> {
    let text_trimmed = text.trim();

    // Choose the prompt and voice by language.
    let detected_lang = detect_language(text_trimmed);
    let voice_name = voice.unwrap_or_else(|| {
        if detected_lang == "ja" {
            "Kore".to_string() // Default Japanese voice.
        } else {
            "Zephyr".to_string() // Default English voice.
        }
    });
    let speech_prompt = if detected_lang == "ja" {
        format!("以下の日本語テキストをゆっくりと明瞭に、聞き取りやすい速度で読み上げてください。一つ一つの言葉を丁寧に発音してください。\n\n{}", text_trimmed)
    } else {
        format!("Please read the following English text slowly and clearly at an easy-to-understand pace. Pronounce each word carefully.\n\n{}", text_trimmed)
    };

    // Cache by prompt and voice.
    let cache_key = format!("{}:{}", speech_prompt, voice_name);

    // Look for cached audio.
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

        // Read the configured API key.
        let config = config::load().await?;
        let api_key = config
            .google_gemini_api_key
            .clone()
            .ok_or("google_gemini_api_key not found in config file")?;

        let client = get_http_client();
        let api_url = "https://generativelanguage.googleapis.com/v1beta/models/gemini-2.5-flash-preview-tts:generateContent";

        // Build the Gemini TTS request.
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
            let error_text = response
                .text()
                .await
                .unwrap_or_else(|_| "Unknown error".to_string());
            let error_msg = format!("Gemini API error {}: {}", status, error_text);
            eprintln!("{}", error_msg);
            return Err(error_msg);
        }

        // Parse the JSON response.
        let response_json: serde_json::Value = response.json().await.map_err(|e| {
            let error_msg = format!("Failed to parse response: {}", e);
            eprintln!("{}", error_msg);
            error_msg
        })?;

        // Get base64-encoded audio.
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

        // Decode the raw PCM bytes.
        use base64::Engine;
        let pcm_bytes = base64::engine::general_purpose::STANDARD
            .decode(audio_data)
            .map_err(|e| format!("Failed to decode base64 audio data: {}", e))?;

        // Convert little-endian PCM to i16 samples.
        let mut pcm_samples = Vec::new();
        for chunk in pcm_bytes.chunks_exact(2) {
            let sample = i16::from_le_bytes([chunk[0], chunk[1]]);
            pcm_samples.push(sample);
        }

        // Gemini returns 24 kHz, 16-bit mono audio.
        let spec = hound::WavSpec {
            channels: 1,         // mono
            sample_rate: 24000,  // 24kHz
            bits_per_sample: 16, // 16-bit
            sample_format: hound::SampleFormat::Int,
        };

        // Create an in-memory WAV.
        let mut wav_buffer = Cursor::new(Vec::new());
        {
            let mut writer = hound::WavWriter::new(&mut wav_buffer, spec)
                .map_err(|e| format!("Failed to create WAV writer: {}", e))?;

            // Write PCM samples.
            for sample in pcm_samples {
                writer
                    .write_sample(sample)
                    .map_err(|e| format!("Failed to write sample: {}", e))?;
            }

            // Finalize the WAV.
            writer
                .finalize()
                .map_err(|e| format!("Failed to finalize WAV file: {}", e))?;
        }

        // Retrieve the WAV bytes.
        let wav_data = wav_buffer.into_inner();

        // Cache the audio.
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

    // Play audio on another thread.
    std::thread::spawn(move || {
        // Play with rodio.
        use rodio::{Decoder, OutputStream, Sink};

        // Create the output stream.
        let (_stream, stream_handle) = match OutputStream::try_default() {
            Ok(v) => v,
            Err(e) => {
                eprintln!("Failed to create audio output stream: {}", e);
                return;
            }
        };

        // Create the sink.
        let sink = match Sink::try_new(&stream_handle) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("Failed to create audio sink: {}", e);
                return;
            }
        };

        // Decode and play the WAV.
        let cursor = Cursor::new(wav_data);
        let source = match Decoder::new(cursor) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("Failed to decode WAV data: {}", e);
                return;
            }
        };

        sink.append(source);

        // Wait for playback.
        sink.sleep_until_end();
    });

    // Return without blocking.
    Ok(())
}

// Stream from the Anthropic API.
async fn query_anthropic_stream(
    query: String,
    max_tokens: u32,
    temperature: f32,
    system_message: Option<String>,
) -> Result<String, String> {
    let config = config::load().await?;
    let api_key = config
        .anthropic_api_key
        .clone()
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

    // Process the streaming response.
    use futures_util::StreamExt;
    let mut stream = response.bytes_stream();
    let mut result = String::new();
    let mut buffer = String::new();

    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| format!("Failed to read stream chunk: {}", e))?;
        let chunk_str = String::from_utf8_lossy(&chunk);
        buffer.push_str(&chunk_str);

        // Parse SSE event and data lines.
        loop {
            if let Some(event_end) = buffer.find("\n\n") {
                let event_block = buffer[..event_end].to_string();
                buffer = buffer[event_end + 2..].to_string();

                // Find data lines.
                for line in event_block.lines() {
                    if let Some(data) = line.strip_prefix("data: ") {
                        // Parse JSON.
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

// Translate with the Anthropic API.
async fn translate_text_anthropic(text: String, direction: String) -> Result<String, String> {
    let config = config::load().await?;
    let api_key = config
        .anthropic_api_key
        .clone()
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

    // Extract text from content.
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

// Clean up text with the Anthropic API.
async fn clean_text_anthropic(text: String) -> Result<String, String> {
    let config = config::load().await?;
    let api_key = config
        .anthropic_api_key
        .clone()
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

    // Extract text from content.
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

    let metadata =
        fs::metadata(file_path).map_err(|e| format!("Cannot read file metadata: {}", e))?;
    if metadata.len() > MAX_EXTERNAL_FILE_SIZE {
        return Err(format!(
            "File too large: {} bytes (max {} bytes)",
            metadata.len(),
            MAX_EXTERNAL_FILE_SIZE
        ));
    }

    // Treat a NUL byte in the first 8 KB as binary.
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
        return Err(format!(
            "Content too large: {} bytes (max {} bytes)",
            content.len(),
            MAX_EXTERNAL_FILE_SIZE
        ));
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
        // Open without truncating to preserve write-permission checks before rename.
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
    for label in ["about", "licenses"] {
        if let Some(window) = app.get_webview_window(label) {
            window.destroy().map_err(|err| err.to_string())?;
        }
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
        if let Some(about) = application_menu.items()?.first() {
            application_menu.remove(about)?;
        }
        application_menu.insert(
            &MenuItem::with_id(app, "textpad-about", "About Textpad", true, None::<&str>)?,
            0,
        )?;
        application_menu.insert(
            &MenuItem::with_id(
                app,
                "textpad-licenses",
                "Third-Party Licenses",
                true,
                None::<&str>,
            )?,
            1,
        )?;
        application_menu.insert(&update::menu_item(app)?, 2)?;
        // Replace the default Quit item, which bypasses saving.
        if let Some(MenuItemKind::Predefined(quit)) = application_menu.items()?.last() {
            let save_and_quit = MenuItem::with_id(
                app,
                "textpad-save-and-quit",
                quit.text()?,
                true,
                None::<&str>,
            )?;
            application_menu.remove(quit)?;
            application_menu.append(&save_and_quit)?;
        }
    }
    app.set_menu(menu)?;
    app.on_menu_event(|app, event| {
        if event.id() == "textpad-about" || event.id() == "textpad-licenses" {
            let label = if event.id() == "textpad-about" {
                "about"
            } else {
                "licenses"
            };
            app_info::open(app, label);
            return;
        }
        if event.id() == update::MENU_ID {
            update::check(app);
            return;
        }
        if event.id() != "textpad-save-and-quit" {
            return;
        }
        request_quit(app);
    });
    Ok(())
}

/// Keep menu Quit and confirmed Command+Q on the frontend's existing save path.
#[cfg(target_os = "macos")]
fn request_quit<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    if is_frontend_ready().load(Ordering::SeqCst) {
        if let Some(window) = app.get_webview_window("main") {
            if window.emit("textpad-quit-requested", ()).is_ok() {
                return;
            }
        }
    }
    app.exit(0);
}

// Return only non-sensitive frontend settings.
// Skip the override command so startup never waits for 1Password.
#[tauri::command]
fn get_frontend_config() -> Result<config::FrontendConfig, String> {
    let config = config::load_local()?;
    Ok(config::FrontendConfig::from(&config))
}

/// Settings view without secrets (CYBERNEURA-DEV-1301).
/// Only load_override explicitly runs the override command.
/// Otherwise use cached results without blocking.
#[tauri::command]
async fn get_settings(load_override: Option<bool>) -> Result<config::SettingsView, String> {
    config::settings_view(load_override.unwrap_or(false)).await
}

/// Save settings locally; reject keys supplied by the override command.
#[tauri::command]
async fn save_settings(
    patch: settings::SettingsPatch,
    allow_drop_comments: bool,
) -> Result<settings::SaveOutcome, String> {
    config::save_settings(&patch, allow_drop_comments).await
}

/// Test the override command and return its key count without values.
#[tauri::command]
async fn test_config_override_command(command: String) -> Result<usize, String> {
    config::test_override_command(&command).await
}

/// Open the local configuration with the default application.
#[tauri::command]
fn open_config_file() -> Result<(), String> {
    let path = config::ensure_config_file()?;
    tauri_plugin_opener::open_path(&path, None::<&str>)
        .map_err(|e| format!("Failed to open {}: {e}", path.display()))
}

/// Reveal the configuration in Finder.
#[tauri::command]
fn reveal_config_file() -> Result<(), String> {
    let path = config::ensure_config_file()?;
    tauri_plugin_opener::reveal_item_in_dir(&path)
        .map_err(|e| format!("Failed to reveal {}: {e}", path.display()))
}

// Mark the frontend ready and retrieve any pending external file.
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
            app_info::get_app_info,
            app_info::third_party_notices,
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
            {
                install_app_menu(app.handle())?;
                quit::watch_command_q(app.handle());
            }

            speech_recognition::init_speech_recognizer();
            speech_recognition::set_app_handle_for_speech(app.handle().clone());

            // Store a file supplied through the command line.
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
        // Handle Finder Open With and Dock drops on macOS.
        // Opened events exist only on macOS and iOS.
        #[cfg(any(target_os = "macos", target_os = "ios"))]
        if let tauri::RunEvent::Opened { urls } = &event {
            for url in urls {
                if let Ok(path) = url.to_file_path() {
                    if let Some(path_str) = path.to_str() {
                        if is_frontend_ready().load(Ordering::Relaxed) {
                            let _ = app_handle.emit("open-external-file", path_str);
                        } else {
                            // Queue files until the frontend is ready.
                            // Only retain the last URL for this single-document editor.
                            match get_pending_file().lock() {
                                Ok(mut guard) => *guard = Some(path_str.to_string()),
                                Err(poisoned) => {
                                    *poisoned.into_inner() = Some(path_str.to_string())
                                }
                            }
                        }
                    }
                }
            }
        }
    });
}
