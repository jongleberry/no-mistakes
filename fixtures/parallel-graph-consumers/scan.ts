import { readdirSync } from 'node:fs';
import { query } from '@db';

const files = readdirSync(process.cwd());
export const rows = files.map(file => query(file));
