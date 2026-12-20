// node summarize-flow.mjs run-a/rich.json run-b/rich.json ...
// A WinScrolled colour change is an observable update, not a GPU frame.
import { readFile } from 'node:fs/promises';
import { basename, dirname } from 'node:path';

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
  for (let i = 24; i < sent.length; i += 24) {
    const next = points.findIndex(t => t >= sent[i]);
    turns.push(gaps[next - 1]);
  }
  return {
    run, exeSha256: data.exeSha256,
    up: data.up, down: data.down, visibleChanges: points.length - 2,
    p95Us: percentile(gaps, .95), p99Us: percentile(gaps, .99),
    maxUs: Math.max(...gaps), over25ms: gaps.filter(t => t > 25_000).length,
    reversalMedianUs: percentile(turns, .5), reversalMaxUs: Math.max(...turns),
    helperLaunches: data.editor.spawns.length,
    lastLine: data.editor.changes.at(-1)[1], farLine: data.farLine,
    errors: data.editor.errors + data.farErrors, liveWorkers: data.liveWorkers,
  };
}

const rows = [];
for (const file of process.argv.slice(2)) {
  const run = basename(file) === 'rich.json' ? basename(dirname(file)) : basename(file, '.json');
  rows.push(summarize(run, JSON.parse(await readFile(file, 'utf8'))));
}
if (!rows.length) throw Error('Pass the paths to one or more rich.json files');
console.log(JSON.stringify(rows, null, 2));
