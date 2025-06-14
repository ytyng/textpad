use serde::{Deserialize, Serialize};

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

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_http::init())
        .invoke_handler(tauri::generate_handler![greet, create_memento_note])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
