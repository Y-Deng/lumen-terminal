# Lumen / Inline workspace

This is real Neovim. Press i to edit source; press Esc to render in place.
Use j/k, Ctrl-D, Ctrl-U, :split and :q! as usual.

## Mathematics in the document

$$
f(x)=\frac{1}{\sigma\sqrt{2\pi}}\exp\!\left[-\frac{(x-\mu)^2}{2\sigma^2}\right]
$$

The formula above occupies reserved terminal rows, not another panel.

$$ E = mc^2 $$

## An image in the same terminal

![Illustrative local curve](plot.svg)

## Editing stays in Neovim

Normal mode shows the rendered content. Insert, command-line and visual modes
show the original source, so cursor movement, selection and undo stay native.

Try changing mc^2 to mc^3, then press Esc. The original file remains editable.
Use :LumenToggle to disable or enable rich rendering.
Use :LumenRefresh after modifying an image outside Neovim.

## More space to scroll

01. Scroll the document and watch the formula follow its source position.
02. A partially visible block is left as source to avoid incorrect clipping.
03. Other terminal tools still use the regular terminal grid.
04. This prototype supports standalone $$ math blocks and local image lines.
05. Inline $x$ inside a paragraph is not replaced in this version.
06. Remote images are never fetched automatically.
07. Press :q! to return to your terminal.
