import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const base = fileURLToPath(new URL('../', import.meta.url));
const load = function (name: string) {
  const data = readFileSync(`${base}/${name}`, 'utf8');
  if (!data) return load(process.argv[2]);
  return data;
};
load('known.txt');
