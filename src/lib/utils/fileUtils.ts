import { readTextFile, writeTextFile, mkdir } from '@tauri-apps/plugin-fs';
import { homeDir } from '@tauri-apps/api/path';
import { uuidv7 } from 'uuidv7';

export const TEXTPAD_DIR = '.textpad';
export const CURRENT_FILE = 'current.md';

// ホームディレクトリ内の .textpad ディレクトリのパスを取得
export async function getTextpadDir(): Promise<string> {
  const home = await homeDir();
  return `${home}${TEXTPAD_DIR}`;
}

// .textpad ディレクトリを作成（存在しない場合）
export async function ensureTextpadDir(): Promise<void> {
  try {
    const home = await homeDir();
    await mkdir(`${home}${TEXTPAD_DIR}`, { recursive: true });
  } catch (error) {
    console.error('Failed to create textpad directory:', error);
  }
}

// current.md ファイルを読み込み
export async function loadCurrentFile(): Promise<string> {
  try {
    await ensureTextpadDir();
    const home = await homeDir();
    const filePath = `${home}${TEXTPAD_DIR}/${CURRENT_FILE}`;
    const content = await readTextFile(filePath);
    return content;
  } catch (error) {
    console.log('Current file not found, starting with empty content');
    return '';
  }
}

// current.md ファイルに保存
export async function saveCurrentFile(content: string): Promise<void> {
  try {
    await ensureTextpadDir();
    const home = await homeDir();
    const filePath = `${home}${TEXTPAD_DIR}/${CURRENT_FILE}`;
    await writeTextFile(filePath, content);
  } catch (error) {
    console.error('Failed to save current file:', error);
    throw error;
  }
}

// 新しいファイルを作成（現在の内容を UUID7 ファイル名で保存）
export async function createNewFile(content: string): Promise<string> {
  try {
    await ensureTextpadDir();
    const home = await homeDir();
    const fileName = `${uuidv7()}.md`;
    const filePath = `${home}${TEXTPAD_DIR}/${fileName}`;
    await writeTextFile(filePath, content);
    return fileName;
  } catch (error) {
    console.error('Failed to create new file:', error);
    throw error;
  }
}

// 特定のファイルを読み込み
export async function loadFile(fileName: string): Promise<string> {
  try {
    const home = await homeDir();
    const filePath = `${home}${TEXTPAD_DIR}/${fileName}`;
    const content = await readTextFile(filePath);
    return content;
  } catch (error) {
    console.error('Failed to load file:', error);
    throw error;
  }
}

// .textpad ディレクトリ内のファイル一覧を取得
export async function getFileList(): Promise<string[]> {
  try {
    const { readDir } = await import('@tauri-apps/plugin-fs');
    const home = await homeDir();
    const dirPath = `${home}${TEXTPAD_DIR}`;
    const entries = await readDir(dirPath);
    
    return entries
      .filter(entry => entry.isFile && entry.name.endsWith('.md'))
      .map(entry => entry.name)
      .sort((a, b) => {
        // current.md を最初に、その他は名前順
        if (a === CURRENT_FILE) return -1;
        if (b === CURRENT_FILE) return 1;
        return a.localeCompare(b);
      });
  } catch (error) {
    console.error('Failed to get file list:', error);
    return [];
  }
}