import { test } from "node:test";
import assert from "node:assert/strict";
import { kittyPacketIntegrity } from "./graphics-trace.mjs";
test("channel ordering preserves split APC packets", () => {
  assert.deepEqual(
    kittyPacketIntegrity([
      { channel: 1, index: 2, output: "AA\x1b\\" },
      { channel: 1, index: 0, output: "\x1b_" },
      { channel: 1, index: 1, output: "Ga=T;/w" },
    ]),
    { packets: 1, errors: [] },
  );
});
test("CPR injection inside APC is detected", () => {
  assert.equal(
    kittyPacketIntegrity([
      { channel: 1, index: 0, output: "\x1b_Ga=T;/w\x1b[6n\x1b[1;1HAA\x1b\\" },
    ]).errors.length,
    1,
  );
});
test("CPR outside APC remains valid", () => {
  assert.deepEqual(
    kittyPacketIntegrity([
      { channel: 1, index: 0, output: "\x1b[6n\x1b_Ga=T;/wAA\x1b\\\x1b[1;1H" },
    ]),
    { packets: 1, errors: [] },
  );
});
