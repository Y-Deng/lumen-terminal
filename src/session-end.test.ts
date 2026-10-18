import { describe, expect, it } from "vitest";
import { sessionEnd } from "./session-end";

describe("PTY exit disposition", () => {
  it("closes only a successful root process exit", () => {
    expect(sessionEnd({ type: "exit", code: 0 })).toEqual({ action: "close" });
  });
  it("retains nonzero exit diagnostics", () => {
    expect(sessionEnd({ type: "exit", code: 7 })).toEqual({
      action: "retain",
      status: "exited",
      detail: "会话异常结束，退出码 7",
    });
  });
  it.each([null, undefined])("retains unknown exit code %s", (code) => {
    expect(sessionEnd({ type: "exit", code }).action).toBe("retain");
  });
  it("retains transport errors even if followed by exit zero", () => {
    const error = sessionEnd({ type: "error", message: "PTY read failed" });
    expect(error).toEqual({
      action: "retain",
      status: "error",
      detail: "PTY read failed",
    });
    expect(sessionEnd({ type: "exit", code: 0 }, "PTY read failed")).toEqual(
      error,
    );
  });
  it("supplies a diagnostic for empty errors", () => {
    expect(sessionEnd({ type: "error", message: "" })).toEqual({
      action: "retain",
      status: "error",
      detail: "终端连接发生错误",
    });
  });
});
