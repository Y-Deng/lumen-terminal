# Linux development

Linux packaging targets [Rune](../../README.md) and the shared launchers.
The assembly script has been exercised with fixtures only. Native Linux
compilation, package execution and desktop input are unverified for this branch.

The Linux PTY session/pidfd cleanup and Poppler adapters come from the historical
Linux 0.7.7 preview. That branch recorded WSL2/WSLg X11 acceptance; this refactored
workspace must be revalidated separately. See `docs/history/LINUX_0.7.7_SOURCE.md`.

On Ubuntu x86_64, install Git, Node 22+, Python 3.12+, rustup, a C compiler,
binutils, pkg-config, fontconfig, xkbcommon, X11/Wayland development packages
and `poppler-utils`. Prepare both workspaces before offline assembly.

```sh
rustup toolchain install 1.91.1 1.99.1
npm run rune:prepare
cargo +1.91.1 fetch --locked --target x86_64-unknown-linux-gnu
cargo +1.99.1 fetch --locked --target x86_64-unknown-linux-gnu --manifest-path apps/lumen-rune/Cargo.toml
npm run check
npm test
python3 platforms/linux/prepare-linux.py
node platforms/linux/package-linux.mjs runtime/linux-x64 /absolute/new-package
python3 platforms/linux/check-linux-runtime.py /absolute/new-package
/absolute/new-package/lumen-rune --runtime-dir /absolute/new-package
```

The pinned runtime currently targets Linux x86_64; it is not an ARM64 or generic
glibc compatibility claim. Packaging refuses to overwrite a previous directory.
`install-linux.sh` is optional user-level integration, never an automatic step.

Exercise inline previews and color names in `sample.md`, native PDF/Yazi images,
session cleanup, X11/Wayland and keyboard/IME on the actual target.
The launcher check alone does not validate GUI behavior.
