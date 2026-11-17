<script lang="ts">
  // ~/.config/textpad/config.yaml を GUI で編集する Settings 画面 (CYBERNEURA-DEV-1301)。
  // 規則 (ローカルのファイルだけを書く / override の値は読み取り専用で書き戻さない /
  // コメントは一度確認 / 初回の上書き前に .bak) は src-tauri/src/settings.rs にある。
  // CLAUDE.md の「Settings 画面」節も参照。
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import {
    PROVIDERS,
    SECRETS,
    OP_COMMAND_EXAMPLE,
    OVERRIDE_YAML_TEMPLATE,
    buildPatch,
    initialValues,
    isEmptyPatch,
    isOverridden,
    validate,
    type FormValues,
    type Toggle,
    type SaveOutcome,
    type SettingsView,
  } from "$lib/utils/settingsForm";
  import { CONFIG_CHANGED_EVENT } from "$lib/utils/configUtils";

  interface Props {
    onClose: () => void;
    /// 保存した後に呼ぶ
    onSaved?: () => void;
  }

  let { onClose, onSaved }: Props = $props();

  let view = $state<SettingsView | null>(null);
  let loadError = $state<string | null>(null);
  let initial = $state<FormValues | null>(null);
  let values = $state<FormValues | null>(null);
  let saving = $state(false);
  let saveError = $state<string | null>(null);
  let confirmComments = $state(false);
  let confirmDiscard = $state(false);
  let testing = $state(false);
  let testResult = $state<{ ok: boolean; text: string } | null>(null);
  let notice = $state<string | null>(null);

  const toggles = [
    {
      field: "auto_completion_enabled",
      key: "autoCompletion",
      label: "AI auto-completion",
      help: "Suggest a continuation while you type. Option+Enter works even when off.",
    },
    {
      field: "show_invisibles",
      key: "showInvisibles",
      label: "Show whitespace",
      help: "Show spaces, tabs and line ends.",
    },
  ] as const;

  /// 値がファイルに書かれた未知のプロバイダーでも、選択肢から消えて書き換わらないように足す
  const providerChoices = $derived.by(() => {
    const current = values?.llmProvider ?? "";
    return PROVIDERS.some((p) => p.value === current)
      ? PROVIDERS
      : [...PROVIDERS, { value: current, label: current }];
  });

  const OVERRIDDEN_NOTE = "Overridden by 1Password (config_override_command)";
  /// config_override_command が失敗していて、この値を与えるか分からない
  /// (settings.rs の OVERRIDE_UNKNOWN_KEYS)。コマンドが直るまでロックする
  const OVERRIDE_PENDING_NOTE =
    "Locked until config_override_command has been loaded (it may provide this value)";
  const OVERRIDE_UNKNOWN_NOTE =
    "Locked: config_override_command failed, so it is not known whether it provides this value. Fix the command, then reopen this window";

  let loadingOverride = $state(false);

  /// `loadOverride` が true の時だけ config_override_command を実行して待つ
  /// (既定ではキャッシュ済みの結果しか見ない。コマンドが止まっていてもすぐ開けるように)
  const load = async (loadOverride = false) => {
    loadError = null;
    try {
      const settings = await invoke<SettingsView>("get_settings", { loadOverride });
      view = settings;
      initial = initialValues(settings.local);
      values = initialValues(settings.local);
    } catch (e) {
      loadError = String(e);
    }
  };

  let dialog = $state<HTMLDivElement | null>(null);

  onMount(() => {
    // 開いた時にフォーカスを画面へ移す (裏の textarea に入力が続かないように)
    dialog?.focus();
    void load();
  });

  /// Tab / Shift+Tab を画面の中で回す
  const trapTab = (e: KeyboardEvent) => {
    if (e.key !== "Tab" || !dialog) return;
    const focusable = Array.from(
      dialog.querySelectorAll<HTMLElement>(
        "button:not(:disabled), input:not(:disabled), select:not(:disabled), textarea:not(:disabled), [href]",
      ),
    );
    if (focusable.length === 0) {
      e.preventDefault();
      return;
    }
    const first = focusable[0];
    const last = focusable[focusable.length - 1];
    const active = document.activeElement;
    if (e.shiftKey && (active === first || !dialog.contains(active))) {
      e.preventDefault();
      last.focus();
    } else if (!e.shiftKey && (active === last || !dialog.contains(active))) {
      e.preventDefault();
      first.focus();
    }
  };

  const overridden = $derived(view?.overridden ?? []);
  const locked = (field: string) => !view?.editable || isOverridden(overridden, field);
  const errors = $derived(values && initial ? validate(values, initial, overridden) : {});
  const patch = $derived(values && initial ? buildPatch(values, initial, overridden) : {});
  const dirty = $derived(!isEmptyPatch(patch));
  const invalidMessage = (field: string) =>
    view?.local.invalid.find((m) => m.field === field)?.message ?? null;
  const keySet = (field: string) => !!view && view.local.secrets_set.includes(field);

  const requestClose = () => {
    if (dirty && !saving) {
      confirmDiscard = true;
      return;
    }
    onClose();
  };

  const save = async (allowDropComments: boolean) => {
    if (!values || Object.keys(errors).length > 0 || saving) return;
    if (!dirty) {
      onClose();
      return;
    }
    saving = true;
    saveError = null;
    try {
      const outcome = await invoke<SaveOutcome>("save_settings", { patch, allowDropComments });
      if (outcome.status === "needs_comment_confirmation") {
        confirmComments = true;
        return;
      }
      confirmComments = false;
      // エディタ (AceEditor) が自動補完・ホワイトスペース表示を読み直す
      window.dispatchEvent(new CustomEvent(CONFIG_CHANGED_EVENT));
      onSaved?.();
      onClose();
    } catch (e) {
      saveError = String(e);
    } finally {
      saving = false;
    }
  };

  const testCommand = async () => {
    if (!values || testing) return;
    const command = values.overrideCommand.trim();
    if (command === "") return;
    testing = true;
    testResult = null;
    try {
      const count = await invoke<number>("test_config_override_command", { command });
      testResult = {
        ok: true,
        text: `The command works. It overrides ${count} value${count === 1 ? "" : "s"}.`,
      };
    } catch (e) {
      testResult = { ok: false, text: String(e) };
    } finally {
      testing = false;
    }
  };

  const copy = async (text: string, what: string) => {
    try {
      await navigator.clipboard.writeText(text);
      notice = `Copied ${what}`;
    } catch (e) {
      notice = `Could not copy: ${e}`;
    }
  };

  const run = async (command: string) => {
    try {
      await invoke(command);
    } catch (e) {
      notice = String(e);
    }
  };

  const inputClass =
    "w-full rounded border border-neutral-300 dark:border-neutral-600 bg-white dark:bg-neutral-800 px-2 py-1 font-mono text-xs disabled:cursor-not-allowed disabled:opacity-60";
  const smallButton =
    "shrink-0 whitespace-nowrap rounded border border-neutral-300 dark:border-neutral-600 px-2 py-0.5 text-[11px] hover:bg-neutral-100 dark:hover:bg-neutral-700 disabled:opacity-40";
  const muted = "text-neutral-500 dark:text-neutral-400";
</script>

<svelte:window
  onkeydown={(e) => {
    trapTab(e);
    if (e.key === "Escape") {
      e.preventDefault();
      if (confirmComments) confirmComments = false;
      else if (confirmDiscard) confirmDiscard = false;
      else requestClose();
    }
  }}
/>

{#snippet fieldNotes(field: string)}
  {#if isOverridden(overridden, field)}
    <p class="text-[11px] text-amber-600 dark:text-amber-400" data-annotate={`text-overridden-${field}`}>
      {view?.override_pending
        ? OVERRIDE_PENDING_NOTE
        : view?.override_error
          ? OVERRIDE_UNKNOWN_NOTE
          : OVERRIDDEN_NOTE}
    </p>
  {/if}
  {#if invalidMessage(field)}
    <p class="text-[11px] text-amber-600 dark:text-amber-400">{invalidMessage(field)}</p>
  {/if}
  {#if errors[field]}
    <p class="text-[11px] text-red-600 dark:text-red-400" data-annotate={`text-error-${field}`}>
      {errors[field]}
    </p>
  {/if}
{/snippet}

<div
  class="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4"
  role="presentation"
  data-annotate="backdrop-settings"
  onclick={(e) => {
    if (e.target === e.currentTarget) requestClose();
  }}
>
  <div
    class="flex max-h-full w-full max-w-xl flex-col overflow-hidden outline-none rounded-lg border border-neutral-300 dark:border-neutral-700 bg-white dark:bg-neutral-800 text-neutral-900 dark:text-neutral-100 shadow-xl"
    role="dialog"
    aria-modal="true"
    aria-labelledby="settings-title"
    tabindex="-1"
    bind:this={dialog}
  >
    <div class="flex items-center justify-between gap-2 border-b border-neutral-200 dark:border-neutral-700 px-4 py-3">
      <!-- 見出しは h2 / h3 にしない: app.css が回答の Markdown 用に h1〜h6 と pre を
         レイヤー外で装飾していて、ユーティリティで打ち消せないため -->
      <div id="settings-title" role="heading" aria-level="2" class="text-sm font-semibold">
        Settings
      </div>
      <div class="flex gap-2">
        <button
          class={smallButton}
          data-annotate="button-settings-open-file"
          title="Open config.yaml in your text editor (keeps your comments)"
          onclick={() => run("open_config_file")}
        >
          Open config file
        </button>
        <button
          class={smallButton}
          data-annotate="button-settings-reveal"
          title="Show config.yaml in Finder"
          onclick={() => run("reveal_config_file")}
        >
          Show in Finder
        </button>
      </div>
    </div>

    <!-- 保存中と「Load」の読み込み中は入力させない: 保存中の入力は保存に入らず成功すると
         画面が閉じる。読み込みは応答でフォームを作り直すので、待つ間の入力が消える -->
    <fieldset
      class="flex min-w-0 flex-col gap-4 overflow-auto px-4 py-3 text-xs"
      disabled={saving || loadingOverride}
    >
      {#if loadError}
        <p class="whitespace-pre-wrap font-mono text-red-600 dark:text-red-400">{loadError}</p>
      {:else if !view || !values}
        <p class={muted}>Loading...</p>
      {:else}
        <div class={`flex flex-col gap-1 ${muted}`}>
          <p>
            Saved to <span class="font-mono text-neutral-700 dark:text-neutral-300">{view.config_path}</span>.
          </p>
          {#if view.readonly_reason}
            <p class="text-amber-600 dark:text-amber-400" data-annotate="text-settings-readonly">
              Read-only: {view.readonly_reason}
            </p>
          {/if}
          {#if view.override_pending || view.override_error}
            <div class="flex items-center gap-2 text-amber-600 dark:text-amber-400" data-annotate="text-override-pending">
              <span class="flex-1">
                {view.override_pending
                  ? "config_override_command has not been loaded yet, so the values it may provide are locked."
                  : "config_override_command could not be loaded (see below), so the values it may provide are locked."}
                You can still change the command itself.
              </span>
              <button
                type="button"
                class={smallButton}
                data-annotate="button-load-override"
                disabled={loadingOverride || dirty}
                title={dirty ? "Save or discard your changes first" : "Run the command now (1Password may ask you to unlock)"}
                onclick={async () => {
                  loadingOverride = true;
                  await load(true);
                  loadingOverride = false;
                }}
              >
                {loadingOverride ? "Loading..." : view.override_pending ? "Load" : "Retry"}
              </button>
            </div>
          {/if}
          {#if view.override_error}
            <p class="whitespace-pre-wrap text-amber-600 dark:text-amber-400">
              config_override_command failed, so it is not known which values it overrides:
              {view.override_error}
            </p>
          {/if}
          {#if view.editable && view.has_comments}
            <p>
              config.yaml has comments. Saving here rewrites the file without them (you will be
              asked first). Use "Open config file" to keep them.
            </p>
          {/if}
        </div>

        <!-- API keys -->
        <section class="flex flex-col gap-2">
          <div role="heading" aria-level="3" class="font-semibold">API keys</div>
          <p class={muted}>
            Only the key of the provider you use is needed. Keeping them in 1Password is
            recommended: config.yaml then never holds a key in plain text.
          </p>
          {#each SECRETS as key (key.field)}
            <div class="flex flex-col gap-1.5 rounded border border-neutral-200 dark:border-neutral-700 p-2">
              <div class="flex items-center justify-between gap-2">
                <span class="font-medium">{key.label}</span>
                <span class={`text-[11px] ${muted}`}>{key.help}</span>
              </div>
              {#if isOverridden(overridden, key.field)}
                {@render fieldNotes(key.field)}
              {:else}
                <label class="flex items-center gap-2">
                  <input
                    type="radio"
                    name={`mode-${key.field}`}
                    data-annotate={`radio-${key.field}-op`}
                    disabled={locked(key.field)}
                    checked={values.secretMode[key.field] === "op"}
                    onchange={() => {
                      if (values) values.secretMode[key.field] = "op";
                    }}
                  />
                  Get it from 1Password (recommended) — see below
                </label>
                <label class="flex items-center gap-2">
                  <input
                    type="radio"
                    name={`mode-${key.field}`}
                    data-annotate={`radio-${key.field}-direct`}
                    disabled={locked(key.field)}
                    checked={values.secretMode[key.field] === "direct"}
                    onchange={() => {
                      if (values) values.secretMode[key.field] = "direct";
                    }}
                  />
                  Enter it here (stored as plain text in config.yaml)
                </label>
                {#if values.secretMode[key.field] === "direct"}
                  <input
                    class={`${inputClass.replace("w-full ", "")} ml-5 w-[calc(100%-1.25rem)]`}
                    type="password"
                    autocomplete="off"
                    placeholder={keySet(key.field)
                      ? "A key is stored. Type a new one to replace it"
                      : "Paste the key"}
                    data-annotate={`input-${key.field}`}
                    disabled={locked(key.field) || values.removeSecret[key.field]}
                    value={values.secretInput[key.field]}
                    oninput={(e) => {
                      if (values) values.secretInput[key.field] = e.currentTarget.value;
                    }}
                  />
                {/if}
                {#if keySet(key.field)}
                  <label class={`ml-5 flex items-center gap-2 ${muted}`}>
                    <input
                      type="checkbox"
                      data-annotate={`checkbox-remove-${key.field}`}
                      disabled={locked(key.field)}
                      checked={values.removeSecret[key.field]}
                      onchange={(e) => {
                        if (values) values.removeSecret[key.field] = e.currentTarget.checked;
                      }}
                    />
                    Remove the key stored in config.yaml when saving
                  </label>
                {/if}
                {@render fieldNotes(key.field)}
              {/if}
            </div>
          {/each}
        </section>

        <!-- 1Password -->
        <section class="flex flex-col gap-1.5">
          <div role="heading" aria-level="3" class="font-semibold">Keep keys in 1Password (config_override_command)</div>
          <p class={muted}>
            A command whose output (YAML) is merged over config.yaml, so the keys stay in
            1Password. It runs without a shell (no pipes, redirects or variables).
          </p>
          <p class={muted}>1. In 1Password, save this YAML in a field (with your real keys):</p>
          <div class="flex items-start gap-2">
            <div
              class="flex-1 whitespace-pre rounded bg-neutral-100 dark:bg-neutral-800 px-2 py-1 font-mono text-[11px]">{OVERRIDE_YAML_TEMPLATE}</div>
            <button
              type="button"
              class={smallButton}
              data-annotate="button-copy-override-yaml"
              onclick={() => copy(OVERRIDE_YAML_TEMPLATE, "the YAML")}
            >
              Copy
            </button>
          </div>
          <p class={muted}>2. Enter a command that reads that field, then press Test:</p>
          <div class="flex items-center gap-2">
            <input
              class={inputClass}
              placeholder={OP_COMMAND_EXAMPLE}
              data-annotate="input-override-command"
              disabled={locked("config_override_command")}
              value={values.overrideCommand}
              oninput={(e) => {
                if (values) {
                  values.overrideCommand = e.currentTarget.value;
                  values.clearOverrideCommand = false;
                }
                testResult = null;
              }}
            />
            <button
              type="button"
              class={smallButton}
              data-annotate="button-use-op-command"
              title="Put the example into the field (replace the placeholders)"
              disabled={locked("config_override_command") || values.overrideCommand.trim() !== ""}
              onclick={() => {
                if (values) values.overrideCommand = OP_COMMAND_EXAMPLE;
              }}
            >
              Use example
            </button>
            <button
              type="button"
              class={smallButton}
              data-annotate="button-test-override-command"
              title="Run the command now and count the values it overrides (values are not shown)"
              disabled={testing ||
                values.overrideCommand.trim() === "" ||
                !!errors["config_override_command"]}
              onclick={testCommand}
            >
              {testing ? "Testing..." : "Test"}
            </button>
            <button
              type="button"
              class={smallButton}
              data-annotate="button-reset-config_override_command"
              title="Remove the command from config.yaml"
              disabled={locked("config_override_command") ||
                (values.overrideCommand === "" && !values.overrideCommandPresent) ||
                (values.overrideCommand === "" && values.clearOverrideCommand)}
              onclick={() => {
                if (!values) return;
                values.overrideCommand = "";
                values.clearOverrideCommand = true;
                testResult = null;
              }}
            >
              Reset
            </button>
          </div>
          {#if testResult}
            <p
              class={`whitespace-pre-wrap text-[11px] ${testResult.ok ? "text-emerald-600 dark:text-emerald-400" : "text-red-600 dark:text-red-400"}`}
              data-annotate="text-test-override-result"
            >
              {testResult.text}
            </p>
          {/if}
          {@render fieldNotes("config_override_command")}
        </section>

        <!-- AI provider -->
        <section class="flex flex-col gap-1.5">
          <div role="heading" aria-level="3" class="font-semibold">AI provider (llm_provider)</div>
          <p class={muted}>
            Used for AI suggestions, translation and clean-up. Gemini TTS always uses the Gemini key.
          </p>
          <select
            class={`${inputClass} max-w-60`}
            data-annotate="select-llm-provider"
            disabled={locked("llm_provider")}
            value={values.llmProvider}
            onchange={(e) => {
              if (values) values.llmProvider = e.currentTarget.value;
            }}
          >
            {#each providerChoices as choice (choice.value)}
              <option value={choice.value}>{choice.label}</option>
            {/each}
          </select>
          {@render fieldNotes("llm_provider")}
        </section>

        <!-- Editor -->
        <section class="flex flex-col gap-1.5">
          <div role="heading" aria-level="3" class="font-semibold">Editor</div>
          <p class={muted}>
            Read from config.yaml only (config_override_command does not change these). Applied
            as soon as you save.
          </p>
          {#each toggles as item (item.field)}
            <label class="flex items-center justify-between gap-2">
              <span>
                {item.label}
                <span class={`block text-[11px] ${muted}`}>{item.help}</span>
              </span>
              <select
                class={`${inputClass} max-w-48`}
                data-annotate={`select-${item.field}`}
                disabled={!view.editable}
                value={values[item.key]}
                onchange={(e) => {
                  if (values) values[item.key] = e.currentTarget.value as Toggle;
                }}
              >
                <option value="">Default (on)</option>
                <option value="true">On</option>
                <option value="false">Off</option>
              </select>
            </label>
            {@render fieldNotes(item.field)}
          {/each}
        </section>
      {/if}

      {#if saveError}
        <p
          class="whitespace-pre-wrap font-mono text-red-600 dark:text-red-400"
          data-annotate="text-settings-save-error">{saveError}</p>
      {/if}
      {#if notice}
        <p class={muted} data-annotate="text-settings-notice">{notice}</p>
      {/if}
    </fieldset>

    <div class="flex flex-col gap-2 border-t border-neutral-200 dark:border-neutral-700 px-4 py-3 text-xs">
      {#if confirmComments && view}
        <div class="flex flex-col gap-2 rounded border border-amber-500 bg-amber-50 dark:bg-amber-950/40 p-2">
          <p class="text-amber-800 dark:text-amber-200">
            config.yaml has comments. Saving from this window rewrites the file and removes them.
            {view.backup_exists
              ? "The copy made before the first save is at"
              : "A copy of the current file is kept at"}
            <span class="font-mono">{view.backup_path}</span>.
          </p>
          <div class="flex justify-end gap-2">
            <button
              class="rounded border border-neutral-300 dark:border-neutral-600 px-3 py-1"
              data-annotate="button-comments-cancel"
              onclick={() => (confirmComments = false)}
            >
              Cancel
            </button>
            <button
              class="rounded bg-amber-600 px-3 py-1 text-white hover:bg-amber-500"
              data-annotate="button-comments-save-anyway"
              disabled={saving}
              onclick={() => save(true)}
            >
              Save and remove comments
            </button>
          </div>
        </div>
      {:else if confirmDiscard}
        <div class="flex items-center justify-end gap-2">
          <span class="mr-auto text-amber-700 dark:text-amber-300">Discard your changes?</span>
          <button
            class="rounded border border-neutral-300 dark:border-neutral-600 px-3 py-1"
            data-annotate="button-settings-keep-editing"
            onclick={() => (confirmDiscard = false)}
          >
            Keep editing
          </button>
          <button
            class="rounded bg-red-600 px-3 py-1 text-white hover:bg-red-500"
            data-annotate="button-settings-discard"
            onclick={onClose}
          >
            Discard
          </button>
        </div>
      {:else}
        <div class="flex justify-end gap-2">
          <button
            class="rounded border border-neutral-300 dark:border-neutral-600 px-3 py-1"
            data-annotate="button-settings-close"
            onclick={requestClose}
          >
            {dirty ? "Cancel" : "Close"}
          </button>
          <button
            class="rounded bg-blue-600 px-3 py-1 text-white hover:bg-blue-500 disabled:opacity-40"
            data-annotate="button-settings-save"
            disabled={!view?.editable || !dirty || saving || Object.keys(errors).length > 0}
            onclick={() => save(false)}
          >
            {saving ? "Saving..." : "Save"}
          </button>
        </div>
      {/if}
    </div>
  </div>
</div>
