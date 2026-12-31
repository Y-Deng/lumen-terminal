// Isolate the Windows command path from the cost of starting a GUI, shell or PTY.
// Same frozen Yazi tool, same command, alternating runtimes. No user config.
import { spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdirSync, readFileSync, readdirSync } from 'node:fs';
import { join, resolve } from 'node:path';
import assert from 'node:assert/strict';

const args = process.argv.slice(2);
assert.equal(process.platform, 'win32');
assert.equal(args.length, 3, 'Pass alpha.16 runtime, candidate runtime and new output directory');
const [before, after, out] = args.map(name => resolve(name));
mkdirSync(out);
const digest = file => createHash('sha256').update(readFileSync(file)).digest('hex');
const samples = [before, after].map((root, i) => {
  const tool = join(root, 'bin', 'yazi.exe');
  const dir = join(out, String(i));
  mkdirSync(dir);
  const media = join(dir, 'pane');
  mkdirSync(media);
  const env = {
    SystemRoot: process.env.SystemRoot, Path: join(process.env.SystemRoot, 'System32'),
    TEMP: dir, TMP: dir, XDG_CONFIG_HOME: dir, XDG_DATA_HOME: dir, XDG_CACHE_HOME: dir,
    LUMEN_HOME: root, LUMEN_PLUGIN_STATE: join(dir, 'plugins'), LUMEN_EDITOR_SCOPE: 'probe',
    LUMEN_YAZI_STATE: join(dir, 'yazi'), LUMEN_MEDIA_DIR: media, XDG_STATE_HOME: dir,
  };
  const yazi = join(i ? join(root, 'extensions', 'yazi') : root, 'yazi', 'yazi.exe');
  return {
    tool, dir, env, media, aliasSha256: digest(tool), yaziSha256: digest(yazi),
    firstUs: 0, solo: [], concurrent: [],
  };
});
assert.equal(samples[0].yaziSha256, samples[1].yaziSha256, 'Yazi payload changed');
function invoke({ tool, env, dir }) {
  return new Promise((resolve, reject) => {
    const t = performance.now();
    const child = spawn(tool, ['--version'], { windowsHide: true, env, cwd: dir, timeout: 15000 });
    child.on('error', reject);
    let output = '';
    child.stdout.setEncoding('utf8').on('data', chunk => { output += chunk; });
    child.stderr.pipe(process.stderr, { end: false });
    child.on('close', code => {
      const us = Math.round(1000 * (performance.now() - t));
      if (code !== 0 || !/Version:\s+26\.9\.1\b/.test(output)) reject(new Error('Unexpected Yazi exit ' + code));
      else resolve(us);
    });
  });
}
for (let n = 0; n < 43; n++) {
  for (const sample of n % 2 ? samples.toReversed() : samples) {
    if (!n) sample.firstUs = await invoke(sample);
    else if (n <= 30) sample.solo.push(await invoke(sample));
    else sample.concurrent.push(...await Promise.all(Array.from({ length: 4 }, () => invoke(sample))));
    assert.deepEqual(readdirSync(sample.media), [], 'Abandoned permission record');
  }
}
function summary(us) {
  us.sort((a,b) => a - b);
  const q = pct => us[Math.ceil(us.length * pct / 100) - 1];
  return { n: us.length, p50us: q(50), p95us: q(95), p99us: q(99) };
}
console.log(JSON.stringify(samples.map(({ aliasSha256, yaziSha256, firstUs, solo, concurrent }) => ({
  aliasSha256, yaziSha256, firstUs, solo: summary(solo), concurrent: summary(concurrent),
})), null, 2));
