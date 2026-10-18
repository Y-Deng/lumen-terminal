export interface SessionEndEvent {
  type: "exit" | "error";
  code?: number | null;
  message?: string;
}

// Only a confirmed successful PTY child exit removes its pane. Missing exit
// codes and transport failures must not silently discard diagnostic output.
export function sessionEnd(event: SessionEndEvent, previousError?: string) {
  const error =
    event.type === "error"
      ? event.message || "终端连接发生错误"
      : previousError;
  if (error)
    return { action: "retain", status: "error", detail: error } as const;
  if (event.code === 0) return { action: "close" } as const;
  return {
    action: "retain",
    status: "exited",
    detail:
      event.code == null
        ? "会话已结束，未取得退出码"
        : `会话异常结束，退出码 ${event.code}`,
  } as const;
}
