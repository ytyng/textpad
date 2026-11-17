// Settings 画面 (CYBERNEURA-DEV-1301) のフォームの論理: 検証と保存パッチの組み立て。
// tests/settings-form.test.mts から直接呼べるよう純関数にしてある。
// バックエンド (src-tauri/src/settings.rs) も同じ検証をやり直す。ここの検証は送る前に
// 項目の横へ出すためのもので、両者は揃えておくこと。

/// 保存要求の 1 項目: 値を書く / キーを消す (= 既定値に戻す)。要求に無い項目はそのまま。
export type Change<T> = { op: 'set'; value: T } | { op: 'unset' };

export interface SettingsPatch {
  d_ytyng_api_token?: Change<string>;
  google_gemini_api_key?: Change<string>;
  anthropic_api_key?: Change<string>;
  openai_api_key?: Change<string>;
  llm_provider?: Change<string>;
  config_override_command?: Change<string>;
  auto_completion_enabled?: Change<boolean>;
  show_invisibles?: Change<boolean>;
}

/// ローカルの config.yaml の値 (マージ済みではない)。秘密は有無だけ。
export interface LocalSettings {
  llm_provider: string | null;
  auto_completion_enabled: boolean | null;
  show_invisibles: boolean | null;
  config_override_command: string | null;
  /// キーがファイルにあるか (値が空・不正でも true)
  config_override_command_present: boolean;
  secrets_set: string[];
  invalid: { field: string; message: string }[];
}

export interface SettingsView {
  config_path: string;
  editable: boolean;
  readonly_reason: string | null;
  has_comments: boolean;
  backup_path: string;
  backup_exists: boolean;
  local: LocalSettings;
  overridden: string[];
  override_error: string | null;
  /// config_override_command をまだ読み込んでいない (読み込み中) ので、上書きされうる項目をロック中
  override_pending: boolean;
}

export type SaveOutcome =
  | { status: 'saved'; path: string; changed: boolean; backup_created: string | null }
  | { status: 'needs_comment_confirmation' };

export const SECRETS = [
  { field: 'anthropic_api_key', label: 'Anthropic API key', help: 'AI suggestions, translation and clean-up when the provider is Anthropic' },
  { field: 'google_gemini_api_key', label: 'Google Gemini API key', help: 'Gemini provider and Gemini TTS (read aloud)' },
  { field: 'openai_api_key', label: 'OpenAI API key', help: 'History summaries when on-device fm is not available' },
  { field: 'd_ytyng_api_token', label: 'Memento API token', help: 'Save to Memento' },
] as const;

export type SecretField = (typeof SECRETS)[number]['field'];

export const PROVIDERS = [
  { value: '', label: 'Default (Anthropic)' },
  { value: 'anthropic', label: 'Anthropic (Claude)' },
  { value: 'gemini', label: 'Google Gemini' },
];

/// 真偽値の項目: '' = 未設定 (既定は有効) / 'true' / 'false'
export type Toggle = '' | 'true' | 'false';

export const OP_COMMAND_EXAMPLE = 'op read "op://<vault>/<item>/<field>"';

/// 1Password のその欄に入れる YAML (config.yaml へマージされる)。
export const OVERRIDE_YAML_TEMPLATE =
  'anthropic_api_key: sk-ant-...\n# google_gemini_api_key: ...\n# openai_api_key: sk-...\n# d_ytyng_api_token: ...\n';

export interface FormValues {
  llmProvider: string;
  overrideCommand: string;
  /// Reset を押した: ファイルの config_override_command を消す (値が空・不正で残っている時も)
  clearOverrideCommand: boolean;
  /// 読み込んだ時、ファイルに config_override_command のキーがあったか
  overrideCommandPresent: boolean;
  autoCompletion: Toggle;
  showInvisibles: Toggle;
  /// 秘密ごとの入力方法。'op' = 1Password (推奨) / 'direct' = config.yaml に書く
  secretMode: Record<SecretField, 'op' | 'direct'>;
  /// 新しく入力した値。空 = 保存済みのものを保つ
  secretInput: Record<SecretField, string>;
  /// 保存時に config.yaml の値を消す
  removeSecret: Record<SecretField, boolean>;
}

const toggle = (value: boolean | null): Toggle => (value === null ? '' : value ? 'true' : 'false');

export function initialValues(local: LocalSettings): FormValues {
  const mode = {} as FormValues['secretMode'];
  const input = {} as FormValues['secretInput'];
  const remove = {} as FormValues['removeSecret'];
  for (const { field } of SECRETS) {
    // ファイルに置いている人にはその状態を見せ、それ以外は 1Password を先に案内する
    mode[field] = local.secrets_set.includes(field) ? 'direct' : 'op';
    input[field] = '';
    remove[field] = false;
  }
  return {
    llmProvider: local.llm_provider ?? '',
    overrideCommand: local.config_override_command ?? '',
    clearOverrideCommand: false,
    overrideCommandPresent: local.config_override_command_present,
    autoCompletion: toggle(local.auto_completion_enabled),
    showInvisibles: toggle(local.show_invisibles),
    secretMode: mode,
    secretInput: input,
    removeSecret: remove,
  };
}

/// `field` の値が config_override_command から来るか (settings.rs の is_overridden と同じ規則)。
export function isOverridden(overridden: string[], field: string): boolean {
  return overridden.some((key) => key === field || field.startsWith(`${key}.`));
}

/// shlex と同じく、閉じていない引用符だけを弾く (バックエンドが拒否する唯一の書き間違い)。
export function validateCommand(text: string): string | null {
  const value = text.trim();
  if (value === '') return null;
  if (/[\r\n\0]/.test(value)) return 'The command must be a single line';
  let quote: string | null = null;
  for (let i = 0; i < value.length; i++) {
    const c = value[i];
    if (quote === null) {
      if (c === '\\') i++;
      else if (c === '"' || c === "'") quote = c;
    } else if (c === quote) {
      quote = null;
    } else if (quote === '"' && c === '\\') {
      i++;
    }
  }
  return quote === null ? null : 'The command has an unclosed quote';
}

export function validateSecret(text: string): string | null {
  const value = text.trim();
  if (value === '') return null;
  return /\s/.test(value) ? 'The value has no spaces' : null;
}

/// ユーザーが変えた項目のエラー (override 由来の項目は除く)。ファイルに元からある値は
/// 判定し直さない (保存は変えた項目しか書かないので、古い値が別の項目の保存を妨げないように)。
export function validate(
  values: FormValues,
  initial: FormValues,
  overridden: string[],
): Record<string, string> {
  const errors: Record<string, string> = {};
  const add = (field: string, changed: boolean, message: string | null) => {
    if (changed && message !== null && !isOverridden(overridden, field)) errors[field] = message;
  };
  add(
    'config_override_command',
    values.overrideCommand.trim() !== initial.overrideCommand.trim(),
    validateCommand(values.overrideCommand),
  );
  for (const { field } of SECRETS) {
    if (values.secretMode[field] === 'direct') {
      add(field, values.secretInput[field].trim() !== '', validateSecret(values.secretInput[field]));
    }
  }
  return errors;
}

function textChange(current: string, initial: string): Change<string> | undefined {
  const now = current.trim();
  if (now === initial.trim()) return undefined;
  return now === '' ? { op: 'unset' } : { op: 'set', value: now };
}

function toggleChange(current: Toggle, initial: Toggle): Change<boolean> | undefined {
  if (current === initial) return undefined;
  return current === '' ? { op: 'unset' } : { op: 'set', value: current === 'true' };
}

/// config_override_command の変更。Reset (`clearOverrideCommand`) で空にした時は、ファイルに
/// キーがあれば消す (値が空・不正で残っていて、テキストの比較では変化が無く見える時も)。
export function commandChange(values: FormValues, initial: FormValues): Change<string> | undefined {
  const now = values.overrideCommand.trim();
  if (now === '' && values.clearOverrideCommand) {
    return initial.overrideCommandPresent ? { op: 'unset' } : undefined;
  }
  return textChange(values.overrideCommand, initial.overrideCommand);
}

/// 保存パッチ: 読み込んだ時から変わった項目だけ。override 由来の項目は入れない。
export function buildPatch(
  values: FormValues,
  initial: FormValues,
  overridden: string[],
): SettingsPatch {
  const patch: SettingsPatch = {};
  const editable = (field: string) => !isOverridden(overridden, field);
  const provider = textChange(values.llmProvider, initial.llmProvider);
  if (provider && editable('llm_provider')) patch.llm_provider = provider;
  const command = commandChange(values, initial);
  if (command && editable('config_override_command')) patch.config_override_command = command;
  // 表示の 2 項目はローカルからしか読まれないので override の対象外 (settings.rs の LOCAL_ONLY_FIELDS)
  const completion = toggleChange(values.autoCompletion, initial.autoCompletion);
  if (completion) patch.auto_completion_enabled = completion;
  const invisibles = toggleChange(values.showInvisibles, initial.showInvisibles);
  if (invisibles) patch.show_invisibles = invisibles;
  for (const { field } of SECRETS) {
    if (!editable(field)) continue;
    const typed = values.secretInput[field].trim();
    if (values.removeSecret[field]) {
      patch[field] = { op: 'unset' };
    } else if (values.secretMode[field] === 'direct' && typed !== '') {
      patch[field] = { op: 'set', value: typed };
    }
  }
  return patch;
}

export const isEmptyPatch = (patch: SettingsPatch) => Object.keys(patch).length === 0;
