// Tauri raw callbacks can arrive out of order. Validate bytes in channel order,
// matching Channel delivery, not callback arrival time.
export function kittyPacketIntegrity(trace) {
  const channels = new Map();
  for (const item of trace)
    if (typeof item.output === "string") {
      if (!channels.has(item.channel)) channels.set(item.channel, []);
      channels.get(item.channel).push(item);
    }
  let packets = 0;
  const errors = [];
  for (const [channel, chunks] of channels) {
    chunks.sort((a, b) => a.index - b.index);
    const bytes = chunks.map((c) => c.output).join("");
    let start = 0;
    while ((start = bytes.indexOf("\x1b_G", start)) >= 0) {
      const end = bytes.indexOf("\x1b", start + 3);
      if (end < 0 || bytes[end + 1] !== "\\")
        errors.push({
          channel,
          offset: start,
          unexpected: bytes.slice(
            end < 0 ? start : end,
            (end < 0 ? start : end) + 30,
          ),
        });
      else packets++;
      start += 3;
    }
  }
  return { packets, errors };
}
