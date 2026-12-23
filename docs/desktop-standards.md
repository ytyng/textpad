# Desktop standards verification

Task: https://taskshoot.com/o/cyberneura/task/CYBERNEURA-DEV-1630

Checked on 2026-12-23. Implementation and static checks do not replace a manual
check of native macOS interactions.

| # | Requirement | Evidence and remaining work |
|---|---|---|
| 1 | English | Updated touched Rust comments, app permission text and development notes. Historical commits are unchanged. Japanese AI prompt text remains to preserve existing language behavior. |
| 2 | MIT | LICENSE identifies ytyng, copyright 2025; Cargo and npm metadata specify MIT. |
| 3 | About | Custom About window displays version followed by local build time. Pure formatting and backend metadata are tested; verify the window on a Mac. |
| 4 | Third-party licenses | Embedded notices, a dedicated window below About, dependency-based generation and CI --check. Verify scrolling offline. |
| 5 | Icons | Existing size-specific artwork, ICNS, Assets.car, generation scripts and macOS icon CI retained. Dock appearance still needs a visual check. |
| 6 | Release | v0.10.0 exists in GitHub Releases and ytyng/homebrew-tap. Existing signed universal release workflow retained; this change bumps to v0.11.0. |
| 7 | Manual updater | Existing signed-version verification and save-before-restart behavior retained. |
| 8 | Introduction | README and feature guide updated. Screenshots in docs/images remain to be captured with an isolated home. |
| 9 | Corporate page | Not applicable: repository owner is ytyng. |
| 10 | Personal bio | https://www.ytyng.com/bio lists Textpad Web, but no desktop Textpad entry was found. The local blog CLI fails because its checkout and Deno are missing; publish the draft below after restoring that environment. |
| 11 | Command+Q | Native event monitor prompts before the existing save-and-quit flow. Verify cancel, second keypress, held-key repeats and menu Quit manually. |
| 12 | Local installation | Credential preflight, hardened signing with microphone entitlement, notarization, staple, Gatekeeper validation and rollback on replacement failure. Three mocked deployment tests cover successful replacement and restoration of directories/dangling symlinks. Execute on a Mac with the signing certificate and Keychain profile. |

## Manual macOS checks

Use a separate HOME with synthetic text; never read or write the normal
`~/.config/textpad`. Do not overwrite the HOME environment variable in your working
shell. Pass it only to the isolated test process.

1. Open About and confirm Version is immediately above the local build date/time.
2. Open Third-Party Licenses; scroll through the embedded notices while offline.
3. Press Command+Q and cancel; ensure the editor remains usable. Hold the shortcut
   to ensure key repeat cannot confirm. Press twice separately and ensure text saves.
4. Choose menu Quit and close the main window with About/licenses open. Confirm
   auxiliary windows do not keep the app running.
5. Make the test file unwritable; quit and confirm that a save error keeps the editor
   open without leaving the quit sheet over it. Repeat while voice input is active.
6. While another native sheet is open, Command+Q must not stack a hidden quit prompt.
7. Run `pnpm local-deploy`, then `spctl -a -vv /Applications/Textpad.app` and
   `xcrun stapler validate /Applications/Textpad.app`. Check microphone access.
8. Capture the editor, Files sidebar and spelling suggestions into docs/images;
   add their links to the feature guide. Never include real notes or credentials.

## Desktop bio draft

**Textpad** — A Markdown scratchpad for macOS with automatic saving, note history,
English spelling checks, AI completion and Japanese/English translation. It can
also turn speech into text and read drafts aloud. AI features require a configured
provider key. [Source and downloads](https://github.com/ytyng/textpad).
