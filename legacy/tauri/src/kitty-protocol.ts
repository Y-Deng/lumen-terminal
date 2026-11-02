// Protocol implementation from the public specification, not kitty application code.
// https://sw.kovidgoyal.net/kitty/graphics-protocol/
export const KITTY_LIMITS = {
  bytes: 32 * 1024 * 1024,
  pixels: 16_777_216,
  storage: 128 * 1024 * 1024,
  images: 256,
  placements: 2048,
};
export type KittyCommand = Record<string, string>;
// Retain only a bounded reply address if validation of the full header fails.
export function kittyErrorAddress(data: string): KittyCommand {
  const header = data.slice(0, 512).split(";", 1)[0],
    result: KittyCommand = {};
  for (const key of ["i", "I", "q"]) {
    const value = header.match(new RegExp(`(?:^|,)${key}=(\\d+)(?:,|$)`))?.[1];
    if (value && Number(value) <= (key === "q" ? 2 : 0xffffffff))
      result[key] = value;
  }
  if (result.i) delete result.I;
  return result;
}
export function parseKitty(data: string): {
  command: KittyCommand;
  payload: string;
} {
  const split = data.indexOf(";");
  const header = split < 0 ? data : data.slice(0, split);
  if (header.length > 512) throw new Error("EINVAL:control data too long");
  const command: KittyCommand = Object.create(null);
  for (const pair of header ? header.split(",") : []) {
    if (!/^[a-zA-Z]=[a-zA-Z0-9+-]+$/.test(pair))
      throw new Error("EINVAL:invalid control data");
    const [key, value] = pair.split("=");
    if (key in command) throw new Error("EINVAL:duplicate key");
    command[key] = value;
  }
  if (command.i && command.I) throw new Error("EINVAL:both i and I specified");
  for (const key of Object.keys(command)) {
    if ("atod".includes(key)) continue;
    const value = Number(command[key]);
    if (
      !/^-?\d+$/.test(command[key]) ||
      !Number.isSafeInteger(value) ||
      value > ("zHV".includes(key) ? 2147483647 : 0xffffffff) ||
      value < ("zHV".includes(key) ? -2147483648 : 0)
    )
      throw new Error("EINVAL:integer out of range");
  }
  return { command, payload: split < 0 ? "" : data.slice(split + 1) };
}
export const number = (c: KittyCommand, key: string, fallback = 0) =>
  c[key] === undefined ? fallback : Number(c[key]);
export function decodeBase64(payload: string): Uint8Array<ArrayBuffer> {
  if (payload.length > Math.ceil(KITTY_LIMITS.bytes / 3) * 4)
    throw new Error("E2BIG:image data exceeds limit");
  const padding = payload.indexOf("=");
  // Linear validation, without a repeated-group regex that can exhaust the
  // engine's regexp stack for multi-megabyte images.
  if (
    payload.length % 4 ||
    /[^A-Za-z0-9+/=]/.test(payload) ||
    (padding !== -1 &&
      (padding < payload.length - 2 ||
        !["=", "=="].includes(payload.slice(padding))))
  )
    throw new Error("EINVAL:invalid base64");
  return Uint8Array.from(atob(payload), (c) => c.charCodeAt(0));
}
export function checkSize(width: number, height: number) {
  if (
    width < 1 ||
    height < 1 ||
    width > 16384 ||
    height > 16384 ||
    width * height > KITTY_LIMITS.pixels
  )
    throw new Error("E2BIG:invalid or excessive image dimensions");
}
export async function inflateBounded(bytes: Uint8Array<ArrayBuffer>) {
  const reader = new Blob([bytes])
    .stream()
    .pipeThrough(new DecompressionStream("deflate"))
    .getReader();
  const chunks: Uint8Array[] = [];
  let size = 0;
  try {
    for (;;) {
      const { value, done } = await reader.read();
      if (done) break;
      size += value.length;
      if (size > KITTY_LIMITS.bytes)
        throw new Error("E2BIG:inflated image exceeds limit");
      chunks.push(value);
    }
  } finally {
    await reader.cancel().catch(() => {});
    reader.releaseLock();
  }
  const result = new Uint8Array(size);
  let offset = 0;
  for (const chunk of chunks) {
    result.set(chunk, offset);
    offset += chunk.length;
  }
  return result;
}
// Numeric protocol alphabet from Unicode 6.0 data, as ordered by the Kitty spec.
// https://github.com/kovidgoyal/kitty/blob/master/gen/rowcolumn-diacritics.txt
export const DIACRITICS =
  `0305 030D 030E 0310 0312 033D 033E 033F 0346 034A 034B 034C 0350 0351 0352 0357 035B 0363 0364 0365 0366 0367 0368 0369 036A 036B 036C 036D 036E 036F 0483 0484 0485 0486 0487 0592 0593 0594 0595 0597 0598 0599 059C 059D 059E 059F 05A0 05A1 05A8 05A9 05AB 05AC 05AF 05C4 0610 0611 0612 0613 0614 0615 0616 0617 0657 0658 0659 065A 065B 065D 065E 06D6 06D7 06D8 06D9 06DA 06DB 06DC 06DF 06E0 06E1 06E2 06E4 06E7 06E8 06EB 06EC 0730 0732 0733 0735 0736 073A 073D 073F 0740 0741 0743 0745 0747 0749 074A 07EB 07EC 07ED 07EE 07EF 07F0 07F1 07F3 0816 0817 0818 0819 081B 081C 081D 081E 081F 0820 0821 0822 0823 0825 0826 0827 0829 082A 082B 082C 082D 0951 0953 0954 0F82 0F83 0F86 0F87 135D 135E 135F 17DD 193A 1A17 1A75 1A76 1A77 1A78 1A79 1A7A 1A7B 1A7C 1B6B 1B6D 1B6E 1B6F 1B70 1B71 1B72 1B73 1CD0 1CD1 1CD2 1CDA 1CDB 1CE0 1DC0 1DC1 1DC3 1DC4 1DC5 1DC6 1DC7 1DC8 1DC9 1DCB 1DCC 1DD1 1DD2 1DD3 1DD4 1DD5 1DD6 1DD7 1DD8 1DD9 1DDA 1DDB 1DDC 1DDD 1DDE 1DDF 1DE0 1DE1 1DE2 1DE3 1DE4 1DE5 1DE6 1DFE 20D0 20D1 20D4 20D5 20D6 20D7 20DB 20DC 20E1 20E7 20E9 20F0 2CEF 2CF0 2CF1 2DE0 2DE1 2DE2 2DE3 2DE4 2DE5 2DE6 2DE7 2DE8 2DE9 2DEA 2DEB 2DEC 2DED 2DEE 2DEF 2DF0 2DF1 2DF2 2DF3 2DF4 2DF5 2DF6 2DF7 2DF8 2DF9 2DFA 2DFB 2DFC 2DFD 2DFE 2DFF A66F A67C A67D A6F0 A6F1 A8E0 A8E1 A8E2 A8E3 A8E4 A8E5 A8E6 A8E7 A8E8 A8E9 A8EA A8EB A8EC A8ED A8EE A8EF A8F0 A8F1 AAB0 AAB2 AAB3 AAB7 AAB8 AABE AABF AAC1 FE20 FE21 FE22 FE23 FE24 FE25 FE26 10A0F 10A38 1D185 1D186 1D187 1D188 1D189 1D1AA 1D1AB 1D1AC 1D1AD 1D242 1D243 1D244`
    .split(" ")
    .map((s) => String.fromCodePoint(parseInt(s, 16)));
export const DIACRITIC_INDEX = new Map(DIACRITICS.map((s, i) => [s, i]));
