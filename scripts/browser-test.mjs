// Own the Vite process directly so test teardown also works in restricted Windows
// environments where Playwright's taskkill-based process-tree cleanup is denied.
import { spawn } from "node:child_process";
import { once } from "node:events";
import { createServer } from "node:net";
const reservation = createServer();
reservation.listen(0, "127.0.0.1");
await once(reservation, "listening");
const port = reservation.address().port;
await new Promise((resolve) => reservation.close(resolve));
const url = `http://127.0.0.1:${port}`;
const server = spawn(
  process.execPath,
  [
    "node_modules/vite/bin/vite.js",
    "--host",
    "127.0.0.1",
    "--port",
    String(port),
    "--strictPort",
  ],
  { windowsHide: true, stdio: ["ignore", "pipe", "pipe"] },
);
let logs = "",
  tests;
server.stdout.on("data", (data) => {
  logs += data;
});
server.stderr.on("data", (data) => {
  logs += data;
});
process.on("SIGINT", () => {
  tests?.kill();
  server.kill();
});
try {
  let ready = false;
  for (let i = 0; i < 60; i++) {
    if (server.exitCode !== null) throw new Error(logs);
    try {
      ready = (await fetch(url, { signal: AbortSignal.timeout(500) })).ok;
    } catch {}
    if (ready) break;
    await new Promise((resolve) => setTimeout(resolve, 250));
  }
  if (!ready) throw new Error(`Vite did not start: ${logs}`);
  tests = spawn(
    process.execPath,
    ["node_modules/@playwright/test/cli.js", "test", ...process.argv.slice(2)],
    {
      windowsHide: true,
      stdio: "inherit",
      env: { ...process.env, LUMEN_TEST_URL: url },
    },
  );
  const [code] = await once(tests, "exit");
  process.exitCode = code ?? 1;
} finally {
  if (server.exitCode === null) {
    server.kill();
    await once(server, "exit");
  }
}
