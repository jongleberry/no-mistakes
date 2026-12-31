import { readFileSync as read } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const base = fileURLToPath(new URL('../', import.meta.url));
const other = fileURLToPath(new URL(process.argv[2], import.meta.url));
const remote = fileURLToPath(new URL('/outside/', import.meta.url));
const loose = fileURLToPath(new URL('../assets', import.meta.url));
function hidden(base: string) { read(`${base}/untouched.txt`); }
read(join(other, 'unknown.txt'));
read(join(base, process.argv[2]));
read(join(base, '/absolute'));
read(`prefix${base}/notes.txt`);
read(`${loose}suffix.txt`);
read(`${base}/${process.argv[2]}.txt`);
function load(name: string) { return read(join(base, name)); }
load(process.argv[2]);
function replaced(name: string) {
  name = process.argv[2];
  return read(`${base}/${name}`);
}
replaced('not-used.txt');
function local(URL: typeof globalThis.URL) {
  const folder = fileURLToPath(new URL('../', import.meta.url));
  return read(join(folder, 'shadowed.txt'));
}
local(globalThis.URL);
