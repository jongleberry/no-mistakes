import fs from 'node:fs';

export function loadDynamic(name: string): string {
  return fs.readFileSync(name, 'utf8');
}
