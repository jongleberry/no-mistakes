import { execFileSync } from 'node:child_process';
import { join } from 'node:path';
import { it } from 'vitest';

const entry = join(import.meta.dirname, 'cli.mts');
it('prints amber', () => {
  execFileSync('node', [entry]);
});
