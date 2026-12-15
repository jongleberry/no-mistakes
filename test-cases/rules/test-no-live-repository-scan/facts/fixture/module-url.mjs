import { readdirSync } from 'node:fs';
import { dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const url = import.meta.url;
readdirSync(dirname(import.meta.url));
readdirSync(dirname(url));
readdirSync(fileURLToPath(dirname(import.meta.url)));
readdirSync(fileURLToPath(dirname(url)));
readdirSync(dirname(fileURLToPath(import.meta.url)));
readdirSync(dirname(import.meta.dirname));
readdirSync(fileURLToPath(new URL('./fixtures', import.meta.url)));
const directoryUrl = dirname(import.meta.url);
readdirSync(directoryUrl);
readdirSync(fileURLToPath(directoryUrl));
