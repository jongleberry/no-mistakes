import { join } from 'node:path';

console.log('cli.mts', 'other.mts', join(import.meta.dirname, 'other.mts'));
