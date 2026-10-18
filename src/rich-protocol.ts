export const RICH_OSC = 777;
export const RICH_PREFIX = "lumen;";
const MAX_PACKET = 1_500_000;
export interface RichItem {
  id: string;
  kind: "math" | "image";
  row: number;
  col: number;
  width: number;
  height: number;
  source?: string;
  data?: string;
  mime?: string;
  alt?: string;
}
export interface RichFrame {
  v: 1;
  owner: "nvim";
  cols: number;
  rows: number;
  items: RichItem[];
  background: string;
  foreground: string;
}
function integer(value: unknown, low: number, high: number): value is number {
  return (
    Number.isInteger(value) && Number(value) >= low && Number(value) <= high
  );
}
export function decodeRichFrame(packet: string): RichFrame | null {
  if (!packet.startsWith(RICH_PREFIX) || packet.length > MAX_PACKET)
    return null;
  try {
    const encoded = packet.slice(RICH_PREFIX.length);
    if (!/^[A-Za-z0-9+/]*={0,2}$/.test(encoded)) return null;
    const bytes = Uint8Array.from(atob(encoded), (c) => c.charCodeAt(0));
    const frame = JSON.parse(
      new TextDecoder("utf-8", { fatal: true }).decode(bytes),
    );
    if (
      frame.v !== 1 ||
      frame.owner !== "nvim" ||
      !integer(frame.cols, 2, 500) ||
      !integer(frame.rows, 2, 300) ||
      !Array.isArray(frame.items) ||
      frame.items.length > 24
    )
      return null;
    const ids = new Set<string>();
    for (const item of frame.items) {
      if (
        typeof item.id !== "string" ||
        item.id.length > 80 ||
        ids.has(item.id)
      )
        return null;
      ids.add(item.id);
      if (
        !integer(item.row, 0, frame.rows - 1) ||
        !integer(item.col, 0, frame.cols - 1) ||
        !integer(item.width, 1, frame.cols) ||
        !integer(item.height, 1, 40) ||
        item.row + item.height > frame.rows ||
        item.col + item.width > frame.cols
      )
        return null;
      if (item.kind === "math") {
        if (typeof item.source !== "string" || item.source.length > 8192)
          return null;
      } else if (item.kind === "image") {
        if (
          ![
            "image/png",
            "image/jpeg",
            "image/gif",
            "image/webp",
            "image/svg+xml",
          ].includes(item.mime) ||
          typeof item.data !== "string" ||
          item.data.length > 750000 ||
          !/^[A-Za-z0-9+/]+={0,2}$/.test(item.data)
        )
          return null;
      } else return null;
      if (
        item.alt !== undefined &&
        (typeof item.alt !== "string" || item.alt.length > 200)
      )
        return null;
    }
    return {
      ...frame,
      background: /^#[0-9a-f]{6}$/i.test(frame.background)
        ? frame.background
        : "#14181b",
      foreground: /^#[0-9a-f]{6}$/i.test(frame.foreground)
        ? frame.foreground
        : "#d6dedc",
    };
  } catch {
    return null;
  }
}
