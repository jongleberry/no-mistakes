import { readFileSync } from 'node:fs';

export const deletedSchema = readFileSync('api/migrations/deleted.json', 'utf8');
