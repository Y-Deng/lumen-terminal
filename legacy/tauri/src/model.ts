export type PreviewKind = "markdown" | "latex" | "image" | "video";
export interface PreviewDoc {
  id: string;
  name: string;
  path: string;
  kind: PreviewKind;
  mime: string;
  content: string;
  version: string;
  size: number;
  native?: boolean;
}
export interface Profile {
  id: string;
  name: string;
  description: string;
  sixel?: boolean;
}
export type SessionStatus = "starting" | "running" | "exited" | "error";
export const TEXT_LIMIT = 2 * 1024 * 1024;
export const MEDIA_LIMIT = 64 * 1024 * 1024;
const formats: Record<string, [PreviewKind, string]> = {
  md: ["markdown", "text/plain"],
  markdown: ["markdown", "text/plain"],
  txt: ["markdown", "text/plain"],
  tex: ["latex", "text/plain"],
  latex: ["latex", "text/plain"],
  png: ["image", "image/png"],
  jpg: ["image", "image/jpeg"],
  jpeg: ["image", "image/jpeg"],
  gif: ["image", "image/gif"],
  webp: ["image", "image/webp"],
  svg: ["image", "image/svg+xml"],
  mp4: ["video", "video/mp4"],
  m4v: ["video", "video/mp4"],
  webm: ["video", "video/webm"],
  ogg: ["video", "video/ogg"],
  ogv: ["video", "video/ogg"],
};
export function classify(name: string, size: number): [PreviewKind, string] {
  const type = formats[name.split(".").pop()!.toLowerCase()];
  if (!type)
    throw new Error("不支持此文件格式。请选择 Markdown、LaTeX、图片或视频。");
  if (size > (isText(type[0]) ? TEXT_LIMIT : MEDIA_LIMIT))
    throw new Error(`文件过大：${isText(type[0]) ? 2 : 64} MB 上限`);
  return type;
}
export function isText(kind: PreviewKind) {
  return kind === "markdown" || kind === "latex";
}
// Split by code points, never through a surrogate pair; four UTF-8 bytes per point at most.
export function inputChunks(input: string, pointsPerChunk = 8192): string[] {
  const chars = Array.from(input),
    result: string[] = [];
  for (let i = 0; i < chars.length; i += pointsPerChunk)
    result.push(chars.slice(i, i + pointsPerChunk).join(""));
  return result;
}
export function markdownSource(
  doc: Pick<PreviewDoc, "kind" | "content">,
): string {
  return doc.kind === "latex"
    ? `$$\n${doc.content.replace(/^\s*\$\$|\$\$\s*$/g, "").trim()}\n$$`
    : doc.content;
}
export function formatSize(size: number) {
  return size < 1024 * 1024
    ? `${Math.max(1, Math.round(size / 1024))} KB`
    : `${(size / 1024 / 1024).toFixed(1)} MB`;
}

export const welcome: PreviewDoc = {
  id: "welcome",
  name: "welcome.md",
  path: "Lumen / 入门",
  kind: "markdown",
  mime: "text/plain",
  version: "",
  size: 0,
  content: `# 让终端，多一种表达。

保留命令行的专注，也让公式、文档和图像有自己的空间。

## 先体验终端中的原位渲染

桌面版点击「原位编辑示例」，启动真实 Neovim：按 i 编辑源码，按 Esc 在原位置看到公式和图片。光标、编辑和撤销仍由 Neovim 负责，Lumen 只负责显示。

> 原位模式需要配套插件；这个侧栏仍可单独用于文件、视频和段落行内公式预览。

## 数学，不必停留在源码

归一化高斯分布可以写成：

$$
f(x)=\\frac{1}{\\sigma\\sqrt{2\\pi}}\\exp\\!\\left[-\\frac{(x-\\mu)^2}{2\\sigma^2}\\right]
$$

行内公式也能自然阅读，例如 $\\int_{-\\infty}^{\\infty} f(x)\\,dx=1$。

## 从这里开始

| 你想做什么 | 如何开始 |
| :--- | :--- |
| 运行命令与 TUI | 新建 PowerShell 或 WSL 终端 |
| 在 Neovim 中原位阅读公式 | 点击「原位编辑示例」，按 i / Esc 切换 |
| 阅读 Markdown / 公式 | 打开 .md 或 .tex 文件 |
| 查看图片与视频 | 点击「打开文件」 |
| 预览终端里的文本 | 选中文字，再点击「预览所选」 |

桌面模式会自动刷新已打开的文档。源码页可临时编辑示例；原始文件不会被修改。
`,
};
export const formula: PreviewDoc = {
  ...welcome,
  id: "formula",
  name: "gaussian.tex",
  kind: "latex",
  path: "Lumen / 公式示例",
  content:
    "\\begin{aligned}\nf(x) &= \\frac{1}{\\sigma\\sqrt{2\\pi}}\\,e^{-(x-\\mu)^2/(2\\sigma^2)} \\\\\n\\mathbb{E}[X] &= \\mu, & \\operatorname{Var}(X) &= \\sigma^2\n\\end{aligned}",
};
