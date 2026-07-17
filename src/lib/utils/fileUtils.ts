import { readTextFile, writeTextFile, mkdir, BaseDirectory, exists } from '@tauri-apps/plugin-fs';
import { homeDir } from '@tauri-apps/api/path';
import { uuidv7 } from 'uuidv7';

export const TEXTPAD_DIR = '.config/textpad';
export const HISTORIES_DIR = '.config/textpad/histories';
export const CURRENT_FILE = 'current.md';

// ホームディレクトリ内の .config/textpad ディレクトリのパスを取得
export async function getTextpadDir(): Promise<string> {
  const home = await homeDir();
  return `${home}/${TEXTPAD_DIR}`;
}

// ホームディレクトリ内の .config/textpad/histories ディレクトリのパスを取得
export async function getHistoriesDir(): Promise<string> {
  const home = await homeDir();
  return `${home}/${HISTORIES_DIR}`;
}

// .config/textpad ディレクトリを作成（存在しない場合）
export async function ensureTextpadDir(): Promise<void> {
  try {
    const dirExists = await exists(TEXTPAD_DIR, { baseDir: BaseDirectory.Home });
    console.log('Textpad directory exists:', dirExists, 'path:', TEXTPAD_DIR);
    
    if (!dirExists) {
      console.log('Creating textpad directory...');
      await mkdir(TEXTPAD_DIR, { baseDir: BaseDirectory.Home, recursive: true });
      console.log('Textpad directory created successfully:', TEXTPAD_DIR);
    }
  } catch (error) {
    console.error('Failed to create textpad directory:', error);
    console.error('Error details:', error);
    throw error; // エラーを再発生させて呼び出し元に通知
  }
}

// .config/textpad/histories ディレクトリを作成（存在しない場合）
export async function ensureHistoriesDir(): Promise<void> {
  try {
    const dirExists = await exists(HISTORIES_DIR, { baseDir: BaseDirectory.Home });
    console.log('Histories directory exists:', dirExists, 'path:', HISTORIES_DIR);
    
    if (!dirExists) {
      console.log('Creating histories directory...');
      await mkdir(HISTORIES_DIR, { baseDir: BaseDirectory.Home, recursive: true });
      console.log('Histories directory created successfully:', HISTORIES_DIR);
    }
  } catch (error) {
    console.error('Failed to create histories directory:', error);
    console.error('Directory path:', HISTORIES_DIR);
    console.error('Error details:', error);
    throw error; // エラーを再発生させて呼び出し元に通知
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
    console.log('新規ファイル作成を開始:', content.substring(0, 50) + '...');
    
    // まずディレクトリを確実に作成（親ディレクトリから順番に）
    await ensureTextpadDir();
    await ensureHistoriesDir();
    
    const fileName = `${uuidv7()}.md`;
    const filePath = `${HISTORIES_DIR}/${fileName}`;
    console.log('作成ファイルパス:', filePath);
    console.log('BaseDirectory.Home を使用してファイル作成中...');
    
    await writeTextFile(filePath, content, { baseDir: BaseDirectory.Home });
    console.log('新規ファイル作成成功:', fileName);
    return fileName;
  } catch (error) {
    console.error('新規ファイル作成エラー:', error);
    console.error('Error type:', typeof error);
    console.error('Error message:', error instanceof Error ? error.message : String(error));
    console.error('HISTORIES_DIR:', HISTORIES_DIR);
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

// ファイルの先頭50文字をプレビュー用に読み込み
export async function loadFilePreview(fileName: string): Promise<string> {
  try {
    const content = await readTextFile(`${HISTORIES_DIR}/${fileName}`, { baseDir: BaseDirectory.Home });
    return content.substring(0, 50).trim();
  } catch (error) {
    console.error('Failed to load file preview:', error);
    return '';
  }
}

// .config/textpad/histories ディレクトリ内のファイル一覧を取得
export async function getFileList(): Promise<string[]> {
  try {
    const { readDir } = await import('@tauri-apps/plugin-fs');
    const entries = await readDir(HISTORIES_DIR, { baseDir: BaseDirectory.Home });
    
    return entries
      .filter(entry => entry.isFile && entry.name.endsWith('.md'))
      .map(entry => entry.name)
      .sort((a, b) => b.localeCompare(a)) // 逆順ソート（新しいファイルが上に）
      .slice(0, 200); // 直近 200件 に制限
  } catch (error) {
    console.error('Failed to get file list:', error);
    return [];
  }
}