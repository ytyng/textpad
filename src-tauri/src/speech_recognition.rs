#[cfg(target_os = "macos")]
use std::sync::Arc;
// Mutex / AppHandle は cfg の外 (グローバルの recognizer とコマンド) でも使うので常に import する
use std::sync::Mutex;
#[cfg(target_os = "macos")]
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::AppHandle;
#[cfg(target_os = "macos")]
use tauri::Emitter;

#[cfg(target_os = "macos")]
use objc::runtime::{Class, Object, BOOL, YES, NO};
#[cfg(target_os = "macos")]
use objc::{msg_send, sel, sel_impl};
#[cfg(target_os = "macos")]
use core_foundation::base::TCFType;
#[cfg(target_os = "macos")]
use core_foundation::string::CFString;
#[cfg(target_os = "macos")]
use objc_id::{Id, Owned};
#[cfg(target_os = "macos")]
use block::ConcreteBlock;

#[derive(serde::Serialize, Clone)]
pub struct SpeechRecognitionResult {
    pub text: String,
    pub is_final: bool,
}

#[derive(serde::Serialize, Clone)]
pub struct SpeechRecognitionError {
    pub error: String,
}

pub struct SpeechRecognizer {
    #[cfg(target_os = "macos")]
    is_listening: Arc<AtomicBool>,
    #[cfg(target_os = "macos")]
    app_handle: Option<AppHandle>,
    #[cfg(target_os = "macos")]
    recognizer: Option<Id<Object, Owned>>,
    #[cfg(target_os = "macos")]
    audio_engine: Option<Id<Object, Owned>>,
    #[cfg(target_os = "macos")]
    recognition_request: Option<Id<Object, Owned>>,
    #[cfg(target_os = "macos")]
    recognition_task: Option<Id<Object, Owned>>,
    #[cfg(target_os = "macos")]
    current_interim_text: Arc<Mutex<String>>,
}

impl SpeechRecognizer {
    pub fn new() -> Self {
        Self {
            #[cfg(target_os = "macos")]
            is_listening: Arc::new(AtomicBool::new(false)),
            #[cfg(target_os = "macos")]
            app_handle: None,
            #[cfg(target_os = "macos")]
            recognizer: None,
            #[cfg(target_os = "macos")]
            audio_engine: None,
            #[cfg(target_os = "macos")]
            recognition_request: None,
            #[cfg(target_os = "macos")]
            recognition_task: None,
            #[cfg(target_os = "macos")]
            current_interim_text: Arc::new(Mutex::new(String::new())),
        }
    }

    pub fn set_app_handle(&mut self, app_handle: AppHandle) {
        #[cfg(target_os = "macos")]
        {
            self.app_handle = Some(app_handle);
        }
    }

    #[cfg(target_os = "macos")]
    pub fn start_recognition(&mut self) -> Result<(), String> {
        if self.is_listening.load(Ordering::Relaxed) {
            return Err("音声認識は既に開始されています".to_string());
        }

        // 音声認識の許可を確認
        self.request_speech_authorization()?;
        
        // 音声認識を開始
        self.start_native_recognition()?;
        
        self.is_listening.store(true, Ordering::Relaxed);
        Ok(())
    }

    #[cfg(not(target_os = "macos"))]
    pub fn start_recognition(&mut self) -> Result<(), String> {
        Err("音声認識は macOS でのみサポートされています".to_string())
    }

    #[cfg(target_os = "macos")]
    pub fn stop_recognition(&mut self) -> Result<(), String> {
        if !self.is_listening.load(Ordering::Relaxed) {
            return Err("音声認識は開始されていません".to_string());
        }

        // 手動停止時に途中結果を最終結果として確定
        if let Ok(interim_text) = self.current_interim_text.lock() {
            if !interim_text.is_empty() {
                println!("手動停止時の途中結果を最終化: {}", interim_text);
                let final_result = SpeechRecognitionResult {
                    text: interim_text.clone(),
                    is_final: true,
                };
                
                if let Some(app_handle) = &self.app_handle {
                    println!("最終結果をフロントエンドに送信します");
                    let _ = app_handle.emit("speech-recognition-result", final_result);
                } else {
                    println!("app_handle が None のため、結果を送信できませんでした");
                }
            } else {
                println!("手動停止時に保存する途中結果がありませんでした");
            }
        }

        self.stop_native_recognition()?;
        self.is_listening.store(false, Ordering::Relaxed);
        
        // 途中結果をクリア
        if let Ok(mut interim_text) = self.current_interim_text.lock() {
            interim_text.clear();
        }
        
        Ok(())
    }

    #[cfg(not(target_os = "macos"))]
    pub fn stop_recognition(&mut self) -> Result<(), String> {
        Err("音声認識は macOS でのみサポートされています".to_string())
    }

    pub fn is_listening(&self) -> bool {
        #[cfg(target_os = "macos")]
        {
            self.is_listening.load(Ordering::Relaxed)
        }
        #[cfg(not(target_os = "macos"))]
        {
            false
        }
    }

    #[cfg(target_os = "macos")]
    fn request_speech_authorization(&self) -> Result<(), String> {
        unsafe {
            // SFSpeechRecognizer クラスを取得
            let sf_speech_recognizer_class = Class::get("SFSpeechRecognizer")
                .ok_or("SFSpeechRecognizer クラスが見つかりません（Speech framework が利用できません）")?;
            
            // 現在の許可状態を確認
            let current_status: i32 = msg_send![sf_speech_recognizer_class, authorizationStatus];
            println!("現在の音声認識許可状態: {}", current_status);
            
            // ステータスの説明
            match current_status {
                0 => println!("音声認識許可状態: NotDetermined"),
                1 => println!("音声認識許可状態: Denied"),
                2 => println!("音声認識許可状態: Restricted"),
                3 => println!("音声認識許可状態: Authorized"),
                _ => println!("音声認識許可状態: Unknown({})", current_status),
            }
            
            // 許可されていない場合はリクエスト
            if current_status != 3 {
                println!("音声認識の許可をリクエストします...");
                let _: () = msg_send![sf_speech_recognizer_class, requestAuthorization:
                    ConcreteBlock::new(|status: i32| {
                        match status {
                            3 => println!("✓ 音声認識が許可されました"),
                            1 => println!("✗ 音声認識が拒否されました"),
                            2 => println!("✗ 音声認識が制限されています"),
                            _ => println!("✗ 音声認識の許可状態が不明です: {}", status),
                        }
                    }).copy()
                ];
                
                // 少し待ってから再確認
                std::thread::sleep(std::time::Duration::from_millis(500));
                let final_status: i32 = msg_send![sf_speech_recognizer_class, authorizationStatus];
                if final_status != 3 {
                    return Err(format!("音声認識が許可されていません。システム設定で許可してください。現在の状態: {}", final_status));
                }
            }
        }
        
        Ok(())
    }

    #[cfg(target_os = "macos")]
    fn start_native_recognition(&mut self) -> Result<(), String> {
        unsafe {
            // SFSpeechRecognizer を作成（日本語）
            let sf_speech_recognizer_class = Class::get("SFSpeechRecognizer")
                .ok_or("SFSpeechRecognizer クラスが見つかりません")?;
            
            // まず利用可能かチェック
            let is_available: BOOL = msg_send![sf_speech_recognizer_class, class];
            println!("SFSpeechRecognizer クラスの可用性: {}", is_available == YES);
            
            // 日本語ロケールを作成
            let locale_class = Class::get("NSLocale")
                .ok_or("NSLocale クラスが見つかりません")?;
            let locale_string = CFString::new("ja-JP");
            let locale: *mut Object = msg_send![locale_class, localeWithLocaleIdentifier: locale_string.as_concrete_TypeRef()];
            
            // SFSpeechRecognizer インスタンスを作成
            let recognizer: *mut Object = msg_send![sf_speech_recognizer_class, alloc];
            let recognizer: *mut Object = msg_send![recognizer, initWithLocale: locale];
            
            if recognizer.is_null() {
                return Err("SFSpeechRecognizer の初期化に失敗しました".to_string());
            }
            
            // 音声認識が利用可能かチェック
            let is_recognizer_available: BOOL = msg_send![recognizer, isAvailable];
            println!("音声認識サービスの可用性: {}", is_recognizer_available == YES);
            
            if is_recognizer_available == NO {
                return Err("音声認識サービスが利用できません。しばらく待ってから再試行してください".to_string());
            }
            
            // AVAudioEngine を作成
            let av_audio_engine_class = Class::get("AVAudioEngine")
                .ok_or("AVAudioEngine クラスが見つかりません")?;
            let audio_engine: *mut Object = msg_send![av_audio_engine_class, new];
            
            if audio_engine.is_null() {
                return Err("AVAudioEngine の初期化に失敗しました".to_string());
            }
            
            // AVAudioSession を設定
            let av_audio_session_class = Class::get("AVAudioSession")
                .ok_or("AVAudioSession クラスが見つかりません")?;
            let audio_session: *mut Object = msg_send![av_audio_session_class, sharedInstance];
            
            // カテゴリーを設定
            let category_string = CFString::new("AVAudioSessionCategoryRecord");
            let _: BOOL = msg_send![audio_session, setCategory: category_string.as_concrete_TypeRef() error: std::ptr::null_mut::<*mut Object>()];
            
            // セッションをアクティブにする
            let _: BOOL = msg_send![audio_session, setActive: YES error: std::ptr::null_mut::<*mut Object>()];
            
            // マイク入力ノードを取得
            let input_node: *mut Object = msg_send![audio_engine, inputNode];
            if input_node.is_null() {
                return Err("マイク入力ノードの取得に失敗しました".to_string());
            }
            
            // SFSpeechAudioBufferRecognitionRequest を作成
            let sf_speech_audio_buffer_request_class = Class::get("SFSpeechAudioBufferRecognitionRequest")
                .ok_or("SFSpeechAudioBufferRecognitionRequest クラスが見つかりません")?;
            let request: *mut Object = msg_send![sf_speech_audio_buffer_request_class, new];
            
            if request.is_null() {
                return Err("SFSpeechAudioBufferRecognitionRequest の初期化に失敗しました".to_string());
            }
            
            // リアルタイム結果を有効にする
            let _: () = msg_send![request, setShouldReportPartialResults: YES];
            
            // 認識タスクを開始
            let app_handle = self.app_handle.clone();
            let interim_text_ref = self.current_interim_text.clone();
            let completion_handler = ConcreteBlock::new(move |result: *mut Object, error: *mut Object| {
                if !error.is_null() {
                    println!("音声認識エラーが発生しました");
                    // エラーの詳細を取得してログ出力
                    let error_description: *mut Object = msg_send![error, localizedDescription];
                    let error_code: i32 = msg_send![error, code];
                    let error_domain: *mut Object = msg_send![error, domain];
                    
                    println!("エラーコード: {}", error_code);
                    
                    if !error_domain.is_null() {
                        let domain_c_string: *const std::os::raw::c_char = msg_send![error_domain, UTF8String];
                        if !domain_c_string.is_null() {
                            if let Ok(domain_text) = std::ffi::CStr::from_ptr(domain_c_string).to_str() {
                                println!("エラードメイン: {}", domain_text);
                            }
                        }
                    }
                    
                    if !error_description.is_null() {
                        let c_string: *const std::os::raw::c_char = msg_send![error_description, UTF8String];
                        if !c_string.is_null() {
                            if let Ok(error_text) = std::ffi::CStr::from_ptr(c_string).to_str() {
                                println!("音声認識エラー詳細: {}", error_text);
                                
                                // 特定のエラーに対する対処
                                if error_code == 203 || error_text.contains("interrupted") {
                                    println!("音声認識が中断されました（正常な停止）");
                                    return;
                                }
                            }
                        }
                    }
                    
                    // エラーを frontend に通知
                    if let Some(ref app_handle) = app_handle {
                        let error_event = SpeechRecognitionError {
                            error: format!("音声認識エラー (コード: {})", error_code),
                        };
                        let _ = app_handle.emit("speech-recognition-error", error_event);
                    }
                    return;
                }
                
                if !result.is_null() {
                    // 結果からテキストを取得
                    let best_transcription: *mut Object = msg_send![result, bestTranscription];
                    if !best_transcription.is_null() {
                        let formatted_string: *mut Object = msg_send![best_transcription, formattedString];
                        if !formatted_string.is_null() {
                            // NSString を Rust の String に変換
                            let c_string: *const std::os::raw::c_char = msg_send![formatted_string, UTF8String];
                            if !c_string.is_null() {
                                if let Ok(text) = std::ffi::CStr::from_ptr(c_string).to_str() {
                                    let is_final: BOOL = msg_send![result, isFinal];
                                    let is_final_bool = is_final == YES;
                                    
                                    // 途中結果を保存
                                    if !is_final_bool {
                                        if let Ok(mut interim_text) = interim_text_ref.lock() {
                                            *interim_text = text.to_string();
                                        }
                                    }
                                    
                                    let recognition_result = SpeechRecognitionResult {
                                        text: text.to_string(),
                                        is_final: is_final_bool,
                                    };
                                    
                                    if let Some(ref app_handle) = app_handle {
                                        let _ = app_handle.emit("speech-recognition-result", recognition_result);
                                    }
                                    
                                    // 最終結果の場合は途中結果をクリア
                                    if is_final_bool {
                                        if let Ok(mut interim_text) = interim_text_ref.lock() {
                                            interim_text.clear();
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }).copy();
            
            let task: *mut Object = msg_send![recognizer, recognitionTaskWithRequest: request resultHandler: completion_handler];
            
            // オーディオフォーマットを設定
            let format: *mut Object = msg_send![input_node, outputFormatForBus: 0u32];
            
            // 音声データをキャプチャするためのタップを設定
            let buffer_size = 1024u32;
            let tap_block = ConcreteBlock::new(move |buffer: *mut Object, _when: *mut Object| {
                let _: () = msg_send![request, appendAudioPCMBuffer: buffer];
            }).copy();
            
            let _: () = msg_send![input_node, installTapOnBus: 0u32 bufferSize: buffer_size format: format block: tap_block];
            
            // オーディオエンジンを開始
            let mut error: *mut Object = std::ptr::null_mut();
            let started: BOOL = msg_send![audio_engine, startAndReturnError: &mut error];
            
            if started == NO || !error.is_null() {
                return Err("オーディオエンジンの開始に失敗しました".to_string());
            }
            
            // インスタンスを保存
            self.recognizer = Some(Id::from_retained_ptr(recognizer));
            self.audio_engine = Some(Id::from_retained_ptr(audio_engine));
            self.recognition_request = Some(Id::from_retained_ptr(request));
            self.recognition_task = Some(Id::from_retained_ptr(task));
            
            if let Some(app_handle) = &self.app_handle {
                let _ = app_handle.emit("speech-recognition-started", ());
            }
        }
        
        Ok(())
    }

    #[cfg(target_os = "macos")]
    fn stop_native_recognition(&mut self) -> Result<(), String> {
        unsafe {
            // 認識タスクをキャンセル
            if let Some(task) = &self.recognition_task {
                let task_ptr: *mut Object = &**task as *const Object as *mut Object;
                let _: () = msg_send![task_ptr, cancel];
                println!("音声認識タスクをキャンセルしました");
            }
            
            // 音声認識リクエストを終了
            if let Some(request) = &self.recognition_request {
                let request_ptr: *mut Object = &**request as *const Object as *mut Object;
                let _: () = msg_send![request_ptr, endAudio];
                println!("音声認識リクエストを終了しました");
            }
            
            // オーディオエンジンを停止
            if let Some(audio_engine) = &self.audio_engine {
                let audio_engine_ptr: *mut Object = &**audio_engine as *const Object as *mut Object;
                
                // 入力ノードのタップを削除
                let input_node: *mut Object = msg_send![audio_engine_ptr, inputNode];
                let _: () = msg_send![input_node, removeTapOnBus: 0u32];
                println!("オーディオタップを削除しました");
                
                let _: () = msg_send![audio_engine_ptr, stop];
                println!("オーディオエンジンを停止しました");
            }
            
            if let Some(app_handle) = &self.app_handle {
                let _ = app_handle.emit("speech-recognition-stopped", ());
            }
            
            self.recognizer = None;
            self.audio_engine = None;
            self.recognition_request = None;
            self.recognition_task = None;
        }
        
        Ok(())
    }
}

// グローバルな音声認識インスタンス
static mut SPEECH_RECOGNIZER: Option<Mutex<SpeechRecognizer>> = None;

pub fn init_speech_recognizer() {
    unsafe {
        SPEECH_RECOGNIZER = Some(Mutex::new(SpeechRecognizer::new()));
    }
}

pub fn get_speech_recognizer() -> Result<&'static Mutex<SpeechRecognizer>, String> {
    unsafe {
        SPEECH_RECOGNIZER.as_ref()
            .ok_or("音声認識が初期化されていません".to_string())
    }
}

#[tauri::command]
pub async fn start_speech_recognition() -> Result<(), String> {
    let recognizer = get_speech_recognizer()?;
    let mut recognizer = recognizer.lock().map_err(|_| "音声認識のロックに失敗しました")?;
    recognizer.start_recognition()
}

#[tauri::command]
pub async fn stop_speech_recognition() -> Result<(), String> {
    let recognizer = get_speech_recognizer()?;
    let mut recognizer = recognizer.lock().map_err(|_| "音声認識のロックに失敗しました")?;
    recognizer.stop_recognition()
}

#[tauri::command]
pub async fn is_speech_recognition_active() -> Result<bool, String> {
    let recognizer = get_speech_recognizer()?;
    let recognizer = recognizer.lock().map_err(|_| "音声認識のロックに失敗しました")?;
    Ok(recognizer.is_listening())
}

pub fn set_app_handle_for_speech(app_handle: AppHandle) {
    if let Ok(recognizer) = get_speech_recognizer() {
        if let Ok(mut recognizer) = recognizer.lock() {
            recognizer.set_app_handle(app_handle);
        }
    }
}