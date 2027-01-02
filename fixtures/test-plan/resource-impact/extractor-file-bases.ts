import { readFileSync as read } from 'node:fs';
import * as paths from 'node:path';
import * as url from 'node:url';

const base = url.fileURLToPath(new URL('../print%20lab/', import.meta.url));
const fetchInk = (name: string) => read(paths.join(base, 'inks', name));
fetchInk('red.txt');
fetchInk(process.argv[2]);
fetchInk('blue.txt');
function shadow(fetchInk: (name: string) => string) { fetchInk('wrong.txt'); }
read(`${base}notes%20raw.txt`);
get('label.txt');
function get(name: string) { return read(`${base}labels/${name}`); }
const lookup = function (key: string) { return read(paths.join(base, key)); };
lookup('paper.txt');
