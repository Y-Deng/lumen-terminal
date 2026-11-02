export const yaziVersion = "26.9.1";
export const yaziArchive = {
  url: `https://github.com/sxyazi/yazi/releases/download/v${yaziVersion}/yazi-x86_64-pc-windows-msvc.zip`,
  sha256: "7c033e5f2de6355fd03d865319053fc97db780275974ed17653c057f5d0f8d21",
};
export const yaziHashes = {
  "yazi.exe":
    "314b30de6f68a783d1e89cdfa72b808495288a9a6f67085f5fe88c02c03044c8",
  "ya.exe": "512ccfed7a956dc979e90a317590df150b7a021bf125778f566332d7343f4d88",
};
export const mimeCommit = "9558da93a257225536c5b2e230152efbe1efbbcf";
const pluginBase = `https://raw.githubusercontent.com/yazi-rs/plugins/${mimeCommit}`;
export const yaziAssets = [
  [
    "yazi-mime/main.lua",
    `${pluginBase}/mime-ext.yazi/main.lua`,
    "1232d8379de77e154ca533689af2e42629dd7574bda5a0a390799849f07607c3",
  ],
  [
    "yazi-mime/local.lua",
    `${pluginBase}/mime-ext.yazi/local.lua`,
    "c2aafe56efc73dc5b44dc23fe83c00e98ffff69859e1bbfe41de760d8350f9c8",
  ],
  [
    "yazi-mime/README.md",
    `${pluginBase}/mime-ext.yazi/README.md`,
    "69674d222df18fc64958be8e7f8b825612b11807ecb7e6e56a102c236bff8ff3",
  ],
  [
    "yazi-mime/LICENSE",
    `${pluginBase}/LICENSE`,
    "06a2b04a7ed4f030a87d10b884fc1a2215c5e91b371f69dfe173448e834f3752",
  ],
  [
    "yazi/LICENSE-ICONS",
    `https://raw.githubusercontent.com/sxyazi/yazi/v${yaziVersion}/LICENSE-ICONS`,
    "dff7f6aef077add7cab5fc8e2449770aea01bbc875058a33e9b8a884ac9fc648",
  ],
  [
    "yazi/LICENSE-TERM",
    `https://raw.githubusercontent.com/sxyazi/yazi/v${yaziVersion}/yazi-term/LICENSE`,
    "aabc8a0969740254081531946238befc85943ac8612f199d0fd4ff83481b48f5",
  ],
];
