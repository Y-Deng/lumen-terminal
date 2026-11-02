import { defineConfig } from "vitest/config";
import react from "@vitejs/plugin-react";

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: {
    port: 4173,
    strictPort: true,
    watch: {
      ignored: [
        "**/src-tauri/**",
        "**/native-test-results/**",
        "**/test-results/**",
        "**/playwright-report/**",
      ],
    },
  },
  build: {
    rollupOptions: {
      output: {
        manualChunks: {
          terminal: [
            "@xterm/xterm",
            "@xterm/addon-webgl",
            "@xterm/addon-fit",
            "@xterm/addon-search",
          ],
          math: ["katex", "rehype-katex", "remark-math"],
          markdown: ["react-markdown", "remark-gfm"],
        },
      },
    },
  },
  test: { include: ["src/**/*.test.ts"], environment: "node" },
});
