# Inline objects in Lumen

## Publishing

From a shell in Lumen, send UTF-8 on stdin to `lumen math`, `lumen markdown`, `lumen table` or `lumen plot`. For local images use `lumen show PATH`. A producer should inherit stdout from the pane. Redirecting the rendered output to a file or a second pipe is rejected. The renderer reads `TERM_PROGRAM`, `LUMEN_MEDIA_DIR` and the current console size. It never installs a shell profile.

Python and C++ examples live under [examples](../examples). In Rust the `lumen-media` workspace crate exposes `show::Display`. Construct it again after a window resize.

```rust
fn main() -> Result<(), String> {
    let pane = lumen_media::show::Display::current()?;
    pane.math(r"f(x)=x^2")?;
    pane.data("x,y\n0,0\n0.5,0.25\n1,1", b',', true, None)
}
```

## Shared contract

`lumen_protocol::ObjectInfo` carries `kind`, literal `source` and an optional `origin`. Supported kinds are `math`, `image`, `pdf`, `table`, `plot`, `code`, `heading`, `paragraph` and `tikz`. The source is limited to 65,536 UTF-8 bytes and the origin to 4,096 bytes. These fields never cause command execution, file opening, network requests or clipboard changes on receipt.

- Shell output reserves terminal rows with a narrow gutter. At the last row the producer writes `OSC 777;lumen;show;BASE64 BEL`, followed by a newline. BASE64 contains a UTF-8 JSON `ShowPacket` with `v=1`, `columns`, `rows`, `asset` and `object`. Column 2 is the zero-based image origin. The object follows the text grid through scrolling and primary/alternate screen changes. Pixel storage is bounded independently of Kitty graphics.
- The producer writes a single LMP frame in its pane's private directory before emitting the packet. A transfer name must match the `asset-show-` namespace. The consumer checks the identifier, size, frame count and signature, consumes it once, and discards the transfer file. Use `Display::publish` instead of crafting file names.
- Neovim keeps its existing measured layout protocol. Optional `object` metadata travels with the corresponding placement. Extra metadata is capped at 512 KiB per frame. Removing metadata must not remove the rendered image.
- Lcode keeps the upstream OpenTUI layout and Kitty transport. A short-lived per-pane index maps raster dimensions and CRC32 of RGBA pixels to a source. Conflicting sources with the same key are suppressed. This heuristic is for matching display data only and is not an authentication mechanism. Unmatched pixels can still be viewed and exported. Inline data URLs are excluded.

## Interaction

Opening the picker snapshots visible placements and shares their immutable pixels. `V` displays the source text. Plot samples and raster positions use the same normalization. Exporting writes a new PNG using the cached pixels, unaffected by viewport zoom. No raw image bytes are forwarded to an editor or model.

Draft, scratch and register transfers require a second user confirmation. Destinations come from live panes in the active workspace, including hidden floats. The application checks process scope, inbox name, instance ID and directory, publishes a single request and waits for acknowledgement. Check the pane number before confirming, especially for workspaces that contain multiple projects. On timeout, inspect the destination before retrying. Lcode only appends text. Neovim uses a disposable buffer or the named `l` register. Existing visual-selection and file-navigation shortcuts are independent.

The runtime interface is local to one instance of Lumen. Shell history is bounded and is not persisted across restarts.
