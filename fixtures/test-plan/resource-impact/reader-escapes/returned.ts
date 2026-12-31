import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const base = fileURLToPath(new URL('../', import.meta.url));
function load(name: string) {
  const data = readFileSync(`${base}/${name}`, 'utf8');
  return data;
}
load('known.txt');
function reader() { return load; }
