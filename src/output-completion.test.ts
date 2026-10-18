import { expect, it, vi } from "vitest";
import { outputCompletion } from "./output-completion";
it("live output acknowledges without clearing its graphics", () => {
  const ack = vi.fn(),
    clear = vi.fn();
  outputCompletion(ack, () => false, clear)();
  expect(ack).toHaveBeenCalledOnce();
  expect(clear).not.toHaveBeenCalled();
});
it("every late packet clears graphics even when exit overtakes enqueue or completion", () => {
  let ended = false;
  const ack = vi.fn(),
    clear = vi.fn();
  const queuedBeforeExit = outputCompletion(ack, () => ended, clear);
  ended = true;
  queuedBeforeExit();
  outputCompletion(ack, () => ended, clear)();
  expect(ack).toHaveBeenCalledTimes(2);
  expect(clear).toHaveBeenCalledTimes(2);
});
