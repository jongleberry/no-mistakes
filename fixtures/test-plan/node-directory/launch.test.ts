import { spawnSync } from 'node:child_process';
import { resolve } from 'node:path';

spawnSync('node', [resolve(__dirname, 'cli.mts'), '--quiet']);
