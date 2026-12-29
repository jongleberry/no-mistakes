import { spawnSync } from 'node:child_process';
import { join } from 'node:path';

const name = process.env.ENTRY;
spawnSync('node', [join(import.meta.dirname, name)]);
