import { readTextFile, writeTextFile, mkdir, BaseDirectory } from '@tauri-apps/plugin-fs';
import { homeDir } from '@tauri-apps/api/path';
import { uuidv7 } from 'uuidv7';

export const TEXTPAD_DIR = '.textpad';
export const HISTORIES_DIR = '.textpad/histories';
export const CURRENT_FILE = 'current.md';

// ホームディレクトリ内の .textpad ディレクトリのパスを取得
export async function getTextpadDir(): Promise<string> {
  const home = await homeDir();
  return `${home}/${TEXTPAD_DIR}`;
}

// .textpad ディレクトリを作成（存在しない場合）
export async function ensureTextpadDir(): Promise<void> {
  try {
    await mkdir(TEXTPAD_DIR, { baseDir: BaseDirectory.Home, recursive: true });
  } catch (error) {
    console.error('Failed to create textpad directory:', error);
  }
}

// .textpad/histories ディレクトリを作成（存在しない場合）
export async function ensureHistoriesDir(): Promise<void> {
  try {
    await mkdir(HISTORIES_DIR, { baseDir: BaseDirectory.Home, recursive: true });
  } catch (error) {
    console.error('Failed to create histories directory:', error);
  }
}

// current.md ファイルを読み込み
export async function loadCurrentFile(): Promise<string> {
  try {
    await ensureTextpadDir();
    const content = await readTextFile(`${TEXTPAD_DIR}/${CURRENT_FILE}`, { baseDir: BaseDirectory.Home });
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
    await writeTextFile(`${TEXTPAD_DIR}/${CURRENT_FILE}`, content, { baseDir: BaseDirectory.Home });
  } catch (error) {
    console.error('Failed to save current file:', error);
    throw error;
  }
}

// 新しいファイルを作成（現在の内容を UUID7 ファイル名で保存）
export async function createNewFile(content: string): Promise<string> {
  try {
    console.log('新規ファイル作成を開始:', content);
    await ensureHistoriesDir();
    const fileName = `${uuidv7()}.md`;
    const filePath = `${HISTORIES_DIR}/${fileName}`;
    console.log('ファイルパス:', filePath);
    await writeTextFile(filePath, content, { baseDir: BaseDirectory.Home });
    console.log('新規ファイル作成成功:', fileName);
    return fileName;
  } catch (error) {
    console.error('新規ファイル作成エラー:', error);
    throw error;
  }
}

// 特定のファイルを読み込み
export async function loadFile(fileName: string): Promise<string> {
  try {
    const content = await readTextFile(`${HISTORIES_DIR}/${fileName}`, { baseDir: BaseDirectory.Home });
    return content;
  } catch (error) {
    console.error('Failed to load file:', error);
    throw error;
  }
}

// .textpad/histories ディレクトリ内のファイル一覧を取得
export async function getFileList(): Promise<string[]> {
  try {
    const { readDir } = await import('@tauri-apps/plugin-fs');
    const entries = await readDir(HISTORIES_DIR, { baseDir: BaseDirectory.Home });
    
    return entries
      .filter(entry => entry.isFile && entry.name.endsWith('.md'))
      .map(entry => entry.name)
      .sort((a, b) => a.localeCompare(b));
  } catch (error) {
    console.error('Failed to get file list:', error);
    return [];
  }
}