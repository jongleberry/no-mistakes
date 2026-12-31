import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const base = fileURLToPath(new URL('../', import.meta.url));
function load(name: string) {
  const data = readFileSync(`${base}/${name}`, 'utf8');
  return data;
}
function unrelated(load: (value: string) => string) {
  return process.argv.map(load);
}
{
  const load = (value: string) => value;
  const stored = { load };
}
load('known.txt');
