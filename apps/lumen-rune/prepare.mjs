// Keep the pinned checkout clean. Cargo only sees the separately patched export.
import { execFileSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, renameSync } from 'node:fs';
import { join, relative, resolve, sep } from 'node:path';
import assert from 'node:assert/strict';

const rev = '521264d37095fc50112d955e08dfcfebd3f56433';
const root = resolve(import.meta.dirname, '../..');
const cache = join(root, 'runtime');
const local = join(cache, 'lumen-rune-src-' + rev.slice(0, 7));
const checkout = process.env.LUMEN_RUNE_CHECKOUT ? resolve(process.env.LUMEN_RUNE_CHECKOUT) : local;
import {input,writeManifest} from './manifest.mjs';
const git = (cwd, ...args) => execFileSync('git', ['-c', 'core.longpaths=true',
  '-c', 'core.autocrlf=false', ...args], {cwd, encoding: 'utf8'}).trim();
const patches = ['win32-wheel.patch', 'win32-ime.patch'].map(p => join(import.meta.dirname, p));
const ime = join(import.meta.dirname, 'src/win32_ime.rs');
const win = 'crates/rune-window/src/win32';
const prefix = dir => '--directory=' + relative(resolve(dir,'../..'), dir).split(sep).join('/');
function check(dir) {
  git(resolve(dir,'../..'), 'apply', prefix(dir), '--reverse', '--check', '--unidiff-zero', ...patches);
  assert.equal(git(resolve(dir,'../..'), 'hash-object', '--', join(dir, win, 'pointer.rs')),
    '8b99560ac4783ce9d81909b6cb0fa4b903fcdf98', 'Unexpected Rune wheel source');
  assert.ok(readFileSync(ime).equals(readFileSync(join(dir, win, 'lumen_ime.rs'))),
    'Unexpected Rune IME source');
}
mkdirSync(cache, {recursive: true});
if (!existsSync(checkout)) {
  if (process.env.LUMEN_RUNE_CHECKOUT || process.argv.includes('--offline') || process.env.CARGO_NET_OFFLINE === 'true')
    throw Error('Missing offline Rune checkout: ' + checkout);
  const temp = mkdtempSync(join(cache, 'rune-git-'));
  git(temp, 'init', '-q');
  git(temp, '-c', 'http.version=HTTP/1.1', 'fetch', '--no-tags', '--depth=1',
    'https://github.com/anomalyco/rune.git', rev);
  git(temp, 'checkout', '-q', '--detach', rev);
  renameSync(temp, checkout);
}
assert.ok(existsSync(join(checkout, '.git')), 'Missing Rune Git checkout');
assert.equal(git(checkout, 'rev-parse', 'HEAD'), rev);
assert.equal(git(checkout, 'status', '--porcelain'), '', 'Expected clean Rune checkout');
if (!existsSync(input)) {
  if(process.env.LUMEN_RUNE_SHARED_INPUT)throw Error('Shared input must already exist');
  const temp = mkdtempSync(join(cache, 'rune-input-'));
  git(checkout, 'checkout-index', '--all', '--prefix=' + temp.split(sep).join('/') + '/');
  git(root, 'apply', prefix(temp), '--unidiff-zero', '--whitespace=error', ...patches);
  copyFileSync(ime, join(temp, win, 'lumen_ime.rs'));
  check(temp);
  renameSync(temp, input);
} else {
  check(input);
}
writeManifest();
console.log('Rune ' + rev + ' with Lumen wheel and IME patches ready');
