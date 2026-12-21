// node summarize-flow.mjs run-a/rich.json run-b/rich.json ...
// A WinScrolled colour change is an observable update, not a GPU frame.
import { readFile } from 'node:fs/promises';
import { basename, dirname, join } from 'node:path';

function percentile(samples, p) {
  return [...samples].sort((a, b) => a - b)[Math.floor(samples.length * p)];
}

function summarize(run, data) {
  const { sent, seen } = data.continuous;
  if (sent.length !== 288 || !seen.length) throw Error('Expected a 288-step rich scroll run');
  const end = sent.at(-1);
  // Include stalls at either edge, exclude the settle period after delivery.
  const points = [0, ...seen.filter(t => t < end), end];
  const gaps = points.slice(1).map((t, i) => t - points[i]);
  const turns = [];
  for (let i = 24; !data.forwardOnly && i < sent.length; i += 24) {
    const next = points.findIndex(t => t >= sent[i]);
    turns.push(gaps[next - 1]);
  }
  return {
    run, exeSha256: data.exeSha256,
    intervalUs: data.intervalUs ?? 10000, recoveredUs: data.recoveredUs,
    vectors: data.editor.vectors, farVectors: data.farVectors, farPictures: data.farPictures,
    up: data.up, down: data.down, visibleChanges: points.length - 2,
    p95Us: percentile(gaps, .95), p99Us: percentile(gaps, .99),
    maxUs: Math.max(...gaps), over25ms: gaps.filter(t => t > 25_000).length,
    forwardOnly: !!data.forwardOnly,
    reversalMedianUs: turns.length ? percentile(turns, .5) : null, reversalMaxUs: turns.length ? Math.max(...turns) : null,
    helperLaunches: data.workers ?? data.editor.spawns.length,
    startup: data.editor.cold,
    lastLine: data.editor.changes.at(-1)[1], farLine: data.farLine,
    errors: data.editor.errors + data.farErrors, liveWorkers: data.liveWorkers,
  };
}

// The fixture starts inside the -c command. Include the editor's earlier
// startup work, bounding the few milliseconds spent evaluating that command.
async function startupWindow(file, mixedUs) {
  if (!mixedUs) return;
  const name = basename(file) === 'rich.json' ? 'startup.log' : basename(file, '.json') + '-startup.log';
  let log;
  try { log = await readFile(join(dirname(file), name), 'utf8'); }
  catch (e) { if (e.code === 'ENOENT') return; throw e; }
  const mark = label => log.split(/\r?\n/).findLast(line => line.endsWith(': ' + label));
  const us = label => Math.round(parseFloat(mark(label)) * 1000);
  const start = us('editing files in windows'), end = us('executing command arguments');
  if (start >= 0 && end >= start) {
    return { firstMixedMinUs: start + mixedUs, firstMixedMaxUs: end + mixedUs };
  }
}
const rows = [];
for (const file of process.argv.slice(2)) {
  const run = basename(file) === 'rich.json' ? basename(dirname(file)) : basename(file, '.json');
  const result = summarize(run, JSON.parse(await readFile(file, 'utf8')));
  Object.assign(result, await startupWindow(file, result.startup?.mixed));
  rows.push(result);
}
if (!rows.length) throw Error('Pass the paths to one or more rich.json files');
console.log(JSON.stringify(rows, null, 2));
