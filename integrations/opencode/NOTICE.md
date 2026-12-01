# Lumen OpenCode TUI adapter

Bundled upstream: OpenCode 2.4.3 (MIT), commit
`4e517ca4987fd57daffef1b47dd16c31c165b114`, from
https://github.com/anomalyco/opencode/tree/4e517ca4987fd57daffef1b47dd16c31c165b114.

Lumen retains the upstream TUI and backend. Its presentation patch adds a
Markdown block renderer to `TextPart`; it does not replace the input, command
palette, session navigation, permission UI, or configured keybindings.
`lcode` runs this pinned fork in the current Lumen PTY. It uses the normal
`latest` channel: the same config/auth paths, `opencode.db`, `service.json`,
and `latest/tui` preferences as the official stable CLI. It discovers an existing
OpenCode service without replacing it because of the presentation version suffix.
Without an existing service it starts an owned backend using the same database
and saved service environment. Explicit `--server`, `--standalone` and upstream
config/data path overrides retain their upstream meaning. Automatic self-update is
disabled so it cannot overwrite the patched executable. User configuration is
read by upstream OpenCode; the launcher does not rewrite it.

On Windows an owned Job Object contains this invocation's process tree. After
the upstream TUI has finished normal UI/session cleanup, it writes a private
completion receipt. The launcher allows 1.5 seconds for remaining global
cleanup, then closes only that job if upstream has not exited. This bounds the
observed Bun/Windows finalization hang; it never times out a still-open TUI.
An existing shared or explicit remote server is outside the job and is not terminated.
The older `lumen` channel database and preferences are left untouched; they are
not automatically merged. Service compatibility is tested against OpenCode 2.4.3,
not every future API version.

The image-based paragraphs, math and tables are produced by Lumen's bounded
MiTeX/Typst worker and displayed through OpenTUI's Kitty image renderable.
Ordinary text and code retain upstream rendering. Rich paragraph text can be
copied with OpenCode's message-copy command; terminal cell selection does not
extract text from pixels. Unsupported rendering retains source and an error.

Only operation inside Lumen is supported. Browser/Web UI assets are omitted
from this CLI build. Other terminals and macOS/Linux are not release-validated.

The editor bridge adds a draft-only append method to the original composer.
Each TUI advertises its current directory and a unique inbox in its pane's private
temporary media directory. Neovim sends an explicitly selected snapshot to one
matching TUI; acknowledgements, limits and expiry prevent blind retries. It does
not call a model, start a server, save the editor buffer or submit the prompt.
The inbox and descriptor are removed when the TUI unmounts.
