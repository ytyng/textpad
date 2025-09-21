[@/Users/ytyng/workspace/textpad/src-tauri/src/lib.rs (L:114-120)]
```
async fn call_gemini_api(
    api_key: &str,
    model: &str,
    request_body: &GeminiRequest,
) -> Result<GeminiResponse, String> {
    let client = get_http_client();
    let api_url = format!("https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent", model);
```
