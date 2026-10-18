// Output bytes and lifecycle events arrive on separate IPC channels. An exit
// notification can overtake the last output packet even after Rust drains PTY.
export function outputCompletion(
  ack: () => void,
  ended: () => boolean,
  clear: () => void,
) {
  return () => {
    ack();
    if (ended()) clear();
  };
}
