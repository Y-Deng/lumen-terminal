import { useEffect, useState } from "react";
import Markdown from "react-markdown";
import remarkGfm from "remark-gfm";
import remarkMath from "remark-math";
import rehypeKatex from "rehype-katex";
import {
  Code2,
  FileText,
  Image,
  Video,
  Radio,
  Copy,
  Maximize2,
  Minimize2,
} from "lucide-react";
import { isText, markdownSource, formatSize, type PreviewDoc } from "./model";
import "katex/dist/katex.min.css";

interface Props {
  doc: PreviewDoc;
  expanded: boolean;
  onExpand(): void;
  onChange(content: string): void;
  onNotice(message: string): void;
}
export function PreviewPane({
  doc,
  expanded,
  onExpand,
  onChange,
  onNotice,
}: Props) {
  const [mode, setMode] = useState<"render" | "source">("render"),
    [url, setUrl] = useState("");
  const [mediaError, setMediaError] = useState(false);
  useEffect(() => {
    setMode("render");
    setMediaError(false);
  }, [doc.id]);
  useEffect(() => {
    if (isText(doc.kind)) {
      setUrl("");
      return;
    }
    const raw = atob(doc.content),
      bytes = Uint8Array.from(raw, (c) => c.charCodeAt(0));
    const objectUrl = URL.createObjectURL(
      new Blob([bytes], { type: doc.mime }),
    );
    setUrl(objectUrl);
    return () => URL.revokeObjectURL(objectUrl);
  }, [doc.content, doc.mime, doc.kind]);
  const Icon =
    doc.kind === "image" ? Image : doc.kind === "video" ? Video : FileText;
  return (
    <section className="preview-pane" aria-label="富媒体预览">
      <div className="pane-heading">
        <span>
          <Icon size={15} />
          <b title={doc.path}>{doc.name}</b>
        </span>
        <div className="toolbar">
          {doc.native && isText(doc.kind) && (
            <span className="live">
              <Radio size={12} /> LIVE
            </span>
          )}
          <button
            className="icon-button"
            onClick={onExpand}
            title={expanded ? "恢复分屏" : "展开预览"}
            aria-label={expanded ? "恢复分屏" : "展开预览"}
          >
            {expanded ? <Minimize2 size={15} /> : <Maximize2 size={15} />}
          </button>
        </div>
      </div>
      <div className="preview-tools">
        <div className="segmented">
          <button
            className={mode === "render" ? "selected" : ""}
            onClick={() => setMode("render")}
          >
            预览
          </button>
          <button
            disabled={!isText(doc.kind)}
            className={mode === "source" ? "selected" : ""}
            onClick={() => setMode("source")}
          >
            <Code2 size={13} /> 源码
          </button>
        </div>
        <span className="type-label">
          {doc.kind === "markdown"
            ? "MARKDOWN"
            : doc.kind === "latex"
              ? "LATEX"
              : doc.mime.split("/")[1].toUpperCase()}
        </span>
      </div>
      {mode === "source" ? (
        <div className="source-view">
          <div className="source-note">
            {doc.native
              ? "只读文件 · 在外部编辑器保存后自动刷新"
              : "临时编辑 · 不会写回原始文件"}
            <button
              className="icon-button"
              title="复制源码"
              aria-label="复制源码"
              onClick={() => {
                void navigator.clipboard
                  .writeText(doc.content)
                  .then(() => onNotice("已复制源码"))
                  .catch(() => onNotice("无法访问剪贴板"));
              }}
            >
              <Copy size={14} />
            </button>
          </div>
          <textarea
            aria-label="预览源码"
            spellCheck={false}
            readOnly={doc.native}
            value={doc.content}
            onChange={(e) => onChange(e.target.value)}
          />
        </div>
      ) : (
        <div
          className={`preview-content ${isText(doc.kind) ? "" : "media-content"}`}
        >
          {isText(doc.kind) ? (
            <article className="markdown-body">
              {doc.kind === "latex" && (
                <div className="formula-caption">
                  FORMULA PREVIEW{" "}
                  <p>支持 KaTeX 数学表达式，不是完整 TeX 文档编译器。</p>
                </div>
              )}
              <Markdown
                remarkPlugins={[remarkGfm, remarkMath]}
                rehypePlugins={[
                  [
                    rehypeKatex,
                    {
                      trust: false,
                      strict: "warn",
                      maxExpand: 1000,
                      maxSize: 20,
                    },
                  ],
                ]}
                skipHtml
                components={{
                  a: ({ children, href }) => (
                    <span
                      className="inert-link"
                      title={`未自动打开外部链接：${href ?? ""}`}
                    >
                      {children}
                    </span>
                  ),
                  img: ({ alt }) => (
                    <span className="blocked-image">
                      图片引用：{alt || "未命名"} · 请单独打开本地图片预览
                    </span>
                  ),
                }}
              >
                {markdownSource(doc)}
              </Markdown>
              {doc.id === "welcome" && (
                <div className="document-signature">
                  <span className="brand-mark small">✳</span> YOUR TERMINAL, IN
                  A NEW LIGHT.
                </div>
              )}
            </article>
          ) : doc.kind === "image" ? (
            <>
              <img
                className="image-preview"
                src={url || undefined}
                alt={doc.name}
                onError={() => setMediaError(true)}
              />
              <div className="media-caption">
                {doc.name} <span>{formatSize(doc.size)}</span>
              </div>
            </>
          ) : (
            <>
              <video
                key={doc.id}
                controls
                preload="metadata"
                src={url || undefined}
                onError={() => setMediaError(true)}
              />
              <div className="media-caption">
                {doc.name}
                <span>本地视频 · 不自动播放</span>
              </div>
            </>
          )}
          {mediaError && (
            <p className="media-error">
              无法解码此文件。视频格式支持取决于系统 WebView；请尝试 H.264 MP4
              或 WebM。
            </p>
          )}
        </div>
      )}
      <div className="preview-footer">
        <span title={doc.path}>{doc.path}</span>
        <span>{doc.native ? "本地文件" : "工作台预览"}</span>
      </div>
    </section>
  );
}
