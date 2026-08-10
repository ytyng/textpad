import { readTextFile, BaseDirectory } from '@tauri-apps/plugin-fs';
import { TEXTPAD_DIR } from './fileUtils';

export interface Config {
  D_YTYNG_API_TOKEN?: string;
  GOOGLE_GEMINI_API_KEY?: string;
  ANTHROPIC_API_KEY?: string;
  LLM_PROVIDER?: string;
  AUTO_COMPLETION_ENABLED?: boolean;
  SHOW_INVISIBLES?: boolean;
}

const CONFIG_FILE = 'config.yaml';

// config.yaml ファイルのパスを取得
function getConfigPath(): string {
  return `${TEXTPAD_DIR}/${CONFIG_FILE}`;
}

// YAML の簡単なパーサー（基本的なキー:値のペアのみサポート）
function parseSimpleYaml(yamlContent: string): Config {
  const config: Config = {};
  const lines = yamlContent.split('\n');
  
  for (const line of lines) {
    const trimmedLine = line.trim();
    if (trimmedLine === '' || trimmedLine.startsWith('#')) {
      continue;
    }
    
    const colonIndex = trimmedLine.indexOf(':');
    if (colonIndex === -1) {
      continue;
    }
    
    const key = trimmedLine.substring(0, colonIndex).trim();
    const value = trimmedLine.substring(colonIndex + 1).trim();
    
    // クォートを除去
    const cleanValue = value.replace(/^["']|["']$/g, '');
    
    if (key === 'D_YTYNG_API_TOKEN') {
      config.D_YTYNG_API_TOKEN = cleanValue;
    } else if (key === 'GOOGLE_GEMINI_API_KEY') {
      config.GOOGLE_GEMINI_API_KEY = cleanValue;
    } else if (key === 'ANTHROPIC_API_KEY') {
      config.ANTHROPIC_API_KEY = cleanValue;
    } else if (key === 'LLM_PROVIDER') {
      config.LLM_PROVIDER = cleanValue;
    } else if (key === 'AUTO_COMPLETION_ENABLED') {
      config.AUTO_COMPLETION_ENABLED = cleanValue.toLowerCase() === 'true';
    } else if (key === 'SHOW_INVISIBLES') {
      config.SHOW_INVISIBLES = cleanValue.toLowerCase() === 'true';
    }
  }
  
  return config;
}

// config.yaml ファイルを読み込み
export async function loadConfig(): Promise<Config> {
  try {
    const configPath = getConfigPath();
    const yamlContent = await readTextFile(configPath, { baseDir: BaseDirectory.Home });
    const config = parseSimpleYaml(yamlContent);
    return config;
  } catch (error) {
    // 設定ファイルが見つからない場合はデフォルト設定を返す
    return {};
  }
}