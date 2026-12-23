# Linux development

For the primary [Rune desktop](../../README.md), see the root development commands. The Iced procedures below cover compatibility builds.

The Linux PTY session/pidfd cleanup and Poppler adapters come from the historical
Linux 0.7.7 preview. That branch recorded WSL2/WSLg X11 acceptance; this refactored
workspace must be revalidated separately. See `docs/history/LINUX_0.7.7_SOURCE.md`.

On Ubuntu, install a C compiler, pkg-config, fontconfig, xkbcommon, X11/Wayland
development packages and `poppler-utils`. Then use the root workspace:

```sh
cargo build --workspace --locked
cargo test --workspace --locked
node tools/check-architecture.mjs
python3 platforms/linux/prepare-linux.py
node platforms/linux/package-linux.mjs runtime/linux-x64 /absolute/new-package
python3 platforms/linux/check-linux-runtime.py /absolute/new-package
/absolute/new-package/lumen-iced --runtime-dir /absolute/new-package
```

The pinned runtime currently targets Linux x86_64; it is not an ARM64 or generic
glibc compatibility claim. Packaging refuses to overwrite a previous directory.
`install-linux.sh` is optional user-level integration, never an automatic step.

The latest 129-check Windows GUI suite has not been ported. `--self-test` on Linux
therefore reports unsupported, rather than executing PowerShell or reporting
false success. Next work: migrate fixture shell operations, rerun the new
inline-height/large-row tests, native PDF/Yazi images, session cleanup, then
validate X11/Wayland, keyboard/IME and package extraction on the actual target.
