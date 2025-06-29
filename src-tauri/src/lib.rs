use serde::{Deserialize, Serialize};
use std::fs;

mod speech_recognition;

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

#[derive(Serialize, Deserialize)]
struct Config {
    #[serde(rename = "GOOGLE_GEMINI_API_KEY")]
    google_gemini_api_key: Option<String>,
    #[serde(rename = "D_YTYNG_API_TOKEN")]
    d_ytyng_api_token: Option<String>,
}

// config.yaml を読み込む
fn load_config() -> Result<Config, String> {
    let home_dir = dirs::home_dir().ok_or("Could not find home directory")?;
    let config_path = home_dir.join(".textpad").join("config.yaml");

    if !config_path.exists() {
        return Ok(Config {
            google_gemini_api_key: None,
            d_ytyng_api_token: None,
        });
    }

    let config_content = fs::read_to_string(&config_path)
        .map_err(|e| format!("Failed to read config file: {}", e))?;

    let config: Config = serde_yaml::from_str(&config_content)
        .map_err(|e| format!("Failed to parse config file: {}", e))?;

    Ok(config)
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
    api_token: String,
    format_type: Option<String>,
    group_id: Option<u32>,
) -> Result<MementoCreateResponse, String> {
    let client = reqwest::Client::new();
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
    // 設定ファイルから API キーを取得
    println!("Loading config...");
    let config = load_config()?;
    println!("Config loaded successfully");

    let api_key = config.google_gemini_api_key
        .ok_or("GOOGLE_GEMINI_API_KEY not found in config file")?;
    println!("API key found");

    let client = reqwest::Client::new();
    let api_url = "https://generativelanguage.googleapis.com/v1beta/models/gemini-2.0-flash-exp:generateContent";

    // プロンプトを作成（続きの文章を生成するように指示）
    let prompt = format!("以下のテキストの続きを自然に書いてください。このテキストは、プログラミングの修正指示をAIエージェントに指示するためのものです。元のテキストは含めず、続きの部分のみを返してください。\n\nテキスト:\n{}", text.trim());

    let request_body = GeminiRequest {
        contents: vec![GeminiContent {
            parts: vec![GeminiPart {
                text: prompt,
            }],
        }],
        generation_config: Some(GeminiGenerationConfig {
            temperature: 0.7,
            max_output_tokens: 100,
        }),
    };

    println!("Sending request to Gemini API...");
    let response = client
        .post(&format!("{}?key={}", api_url, api_key))
        .header("Content-Type", "application/json")
        .json(&request_body)
        .send()
        .await
        .map_err(|e| {
            let error_msg = format!("Network error: {}", e);
            println!("Network error: {}", error_msg);
            error_msg
        })?;

    println!("Response status: {}", response.status());

    if !response.status().is_success() {
        let status = response.status();
        let error_text = response.text().await.unwrap_or_else(|_| "Unknown error".to_string());
        let error_msg = format!("Gemini API error {}: {}", status, error_text);
        println!("{}", error_msg);
        return Err(error_msg);
    }

    let gemini_response: GeminiResponse = response
        .json()
        .await
        .map_err(|e| {
            let error_msg = format!("Failed to parse response: {}", e);
            println!("{}", error_msg);
            error_msg
        })?;

    if let Some(candidate) = gemini_response.candidates.first() {
        if let Some(part) = candidate.content.parts.first() {
            let suggestion = part.text.trim().to_string();
            println!("Generated suggestion: {}", suggestion);
            Ok(suggestion)
        } else {
            let error_msg = "No text found in response".to_string();
            println!("{}", error_msg);
            Err(error_msg)
        }
    } else {
        let error_msg = "No candidates found in response".to_string();
        println!("{}", error_msg);
        Err(error_msg)
    }
}

#[tauri::command]
async fn ask_llm(
    question: String,
) -> Result<String, String> {
    // 設定ファイルから API キーを取得
    println!("Loading config for LLM question...");
    let config = load_config()?;
    println!("Config loaded successfully");

    let api_key = config.google_gemini_api_key
        .ok_or("GOOGLE_GEMINI_API_KEY not found in config file")?;
    println!("API key found");

    let client = reqwest::Client::new();
    let api_url = "https://generativelanguage.googleapis.com/v1beta/models/gemini-2.0-flash-exp:generateContent";

    // LLM への質問プロンプト
    let prompt = format!("以下の質問に日本語で丁寧に回答してください。\n\n質問: {}", question.trim());

    let request_body = GeminiRequest {
        contents: vec![GeminiContent {
            parts: vec![GeminiPart {
                text: prompt,
            }],
        }],
        generation_config: Some(GeminiGenerationConfig {
            temperature: 0.7,
            max_output_tokens: 1000,
        }),
    };

    println!("Sending question to Gemini API...");
    let response = client
        .post(&format!("{}?key={}", api_url, api_key))
        .header("Content-Type", "application/json")
        .json(&request_body)
        .send()
        .await
        .map_err(|e| {
            let error_msg = format!("Network error: {}", e);
            println!("Network error: {}", error_msg);
            error_msg
        })?;

    println!("Response status: {}", response.status());

    if !response.status().is_success() {
        let status = response.status();
        let error_text = response.text().await.unwrap_or_else(|_| "Unknown error".to_string());
        let error_msg = format!("Gemini API error {}: {}", status, error_text);
        println!("{}", error_msg);
        return Err(error_msg);
    }

    let gemini_response: GeminiResponse = response
        .json()
        .await
        .map_err(|e| {
            let error_msg = format!("Failed to parse response: {}", e);
            println!("{}", error_msg);
            error_msg
        })?;

    if let Some(candidate) = gemini_response.candidates.first() {
        if let Some(part) = candidate.content.parts.first() {
            let answer = part.text.trim().to_string();
            println!("Generated answer: {}", answer);
            Ok(answer)
        } else {
            let error_msg = "No text found in response".to_string();
            println!("{}", error_msg);
            Err(error_msg)
        }
    } else {
        let error_msg = "No candidates found in response".to_string();
        println!("{}", error_msg);
        Err(error_msg)
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_http::init())
        .invoke_handler(tauri::generate_handler![
            greet, 
            create_memento_note, 
            get_text_suggestion,
            ask_llm,
            speech_recognition::start_speech_recognition,
            speech_recognition::stop_speech_recognition,
            speech_recognition::is_speech_recognition_active
        ])
        .setup(|app| {
            speech_recognition::init_speech_recognizer();
            speech_recognition::set_app_handle_for_speech(app.handle().clone());
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
