// Aggregate only validated runs. Never export local traces, paths or PIDs.
import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

const roots = process.argv.slice(2);
const readback = roots[0] === '--window-capture';
if (readback) roots.shift();
assert(roots.length, 'Pass windows.ps1 result directories for one version');
function load(dir, name) {
  return JSON.parse(readFileSync(join(dir, name + '.json'), 'utf8'));
}

const runs = roots.map(dir => load(dir, 'run'));
const { sha256, version, os } = runs[0];
for (const run of runs) {
  assert.equal(Boolean(run.capture), readback, 'Do not mix screen samples with PrintWindow');
}
function get(test, name) {
  const i = runs.findIndex(run => run.cases.includes(test));
  assert(i >= 0, 'Missing ' + test);
  assert.equal(runs.filter(run => run.cases.includes(test)).length, 1, 'Duplicate case ' + test);
  assert.equal(runs[i].sha256, sha256);
  assert.equal(runs[i].os, os);
  if (['dense', 'burst', 'rich', 'float'].includes(test)) {
    assert.equal(existsSync(join(roots[i], test, 'capture.txt')), readback, 'Wrong capture mode');
  }
  const data = load(roots[i], test + '/' + name);
  if (data.exeSha256 || data.exe) assert.equal(data.exeSha256 ?? data.exe, sha256);
  return data;
}

function stats(samples, warmup = 0) {
  const us = samples.slice(warmup).sort((a, b) => a - b);
  assert(us.length && us.every(v => Number.isFinite(v) && v >= 0));
  const q = pct => Math.round(us[Math.ceil(us.length * pct / 100) - 1]);
  return { n: us.length, p50us: q(50), p95us: q(95), p99us: q(99), maxUs: q(100) };
}
const dense = get('dense', 'flow');
assert.equal(dense.reports, 126);
const burst = get('burst', 'flow');
assert.equal(burst.reports, 96);
assert.equal(burst.scrolled, 288);
const rich = get('rich', 'rich');
const { sent, seen } = rich.continuous;
assert.equal(sent.length, 288);
assert(!rich.forwardOnly && rich.intervalUs === 10000 && rich.up === 168 && rich.down === 204);
assert(rich.editor.cold.mixed > 0 && rich.editor.lines === 2402);
assert(rich.editor.vectors > 0 && rich.editor.pictures > 0 && rich.editor.errors === 0);
assert(rich.farVectors > 0 && rich.farPictures > 0 && rich.farErrors === 0);
assert(rich.liveWorkers === 0 && rich.recoveredUs > 0 && rich.farLine >= 1750);
const end = sent.at(-1);
const points = [0, ...seen.filter(t => t < end), end];
assert(points.length > 12);
const gaps = points.slice(1).map((t, i) => t - points[i]);
const turns = sent.map((t, i) => i && i % 24 === 0 ? gaps[points.findIndex(x => x >= t) - 1] : null)
  .filter(t => t !== null);
assert.equal(turns.length, 11);

const float = get('float', 'layers');
const result = {
  version, sha256, os,
  visibleInput: stats(dense.typing.samplesUs, 4),
  visibleScroll: stats(dense.wheel.samplesUs, 4),
  burst: { count: burst.count, reports: burst.reports, rows: burst.scrolled },
  rich: {
    firstMixedFromCommandUs: rich.editor.cold.mixed,
    farJumpToMixedUs: rich.recoveredUs,
    down: rich.down, up: rich.up, visibleChanges: points.length - 2,
    visibleGaps: stats(gaps), gapsOver25ms: gaps.filter(us => us > 25000).length,
    reversalGaps: stats(turns), vectors: rich.editor.vectors, pictures: rich.editor.pictures,
    farLine: rich.farLine, farVectors: rich.farVectors, farPictures: rich.farPictures,
    liveWorkers: rich.liveWorkers,
  },
  floatShow: stats(float.show.samplesUs, 4),
  floatHide: stats(float.hide.samplesUs, 4),
};
if (readback) {
  result.sampling = 'PrintWindow client readback including capture overhead';
  result.rich.sendingLag = stats(sent.map((t, i) => t - i * rich.intervalUs));
}
if (!readback || runs.some(run => run.cases.includes('idle'))) {
  const ime = get('ime', 'ime-messages');
  assert.equal(ime.sample, 'a b中文测试人人𠀋c d');
  const rows = get('worker', 'residency').samples;
  assert.equal(rows.at(-1).layouts, 1200);
  result.idle = get('idle', 'idle');
  result.imeMessages = ime.sample;
  result.inputWritten = stats(get('write', 'input').samplesUs, 3);
  result.inputRedrawn = stats(get('echo', 'input').samplesUs, 3);
  result.worker = {
    firstBatchUs: Math.round(1000 * rows[0].ms),
    batches: stats(rows.map(s => s.ms * 1000), 1),
    peakSampledPrivateBytes: Math.max(...rows.map(s => s.privateBytes)),
    peakSampledWorkingBytes: Math.max(...rows.map(s => s.workingBytes)),
  };
}
console.log(JSON.stringify(result, null, 2));
