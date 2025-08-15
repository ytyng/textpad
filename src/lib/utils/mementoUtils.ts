import { loadConfig } from './configUtils';
import { invoke } from '@tauri-apps/api/core';

export interface MementoCreateRequest {
  title: string;
  content: string;
  format_type?: string;
  group_id?: number;
}

export interface MementoCreateResponse {
  id: number;
  title: string;
  content: string;
  created_at: string;
  updated_at: string;
  user_id: number;
  group_id: number | null;
  ace_mode: string;
  format_type?: string;
}

// memento にノートを作成
export async function createMementoNote(
  title: string,
  content: string,
  formatType: string = 'markdown',
  groupId: number = 47
): Promise<{ success: boolean; data?: MementoCreateResponse; error?: string }> {
  try {
    // 設定ファイルから API トークンを取得
    const config = await loadConfig();
    const authToken = config.D_YTYNG_API_TOKEN;
    
    if (!authToken) {
      return {
        success: false,
        error: 'API トークンが設定されていません。~/.config/textpad/config.yaml に D_YTYNG_API_TOKEN を設定してください。'
      };
    }
    
    // Tauri コマンドを呼び出し
    const result = await invoke<MementoCreateResponse>('create_memento_note', {
      title: title.trim(),
      content: content.trim(),
      apiToken: authToken,
      formatType: formatType,
      groupId: groupId
    });
    
    return {
      success: true,
      data: result
    };
  } catch (error) {
    const errorMessage = error instanceof Error ? error.message : String(error);
    
    return {
      success: false,
      error: `memento への保存に失敗しました: ${errorMessage}`
    };
  }
}