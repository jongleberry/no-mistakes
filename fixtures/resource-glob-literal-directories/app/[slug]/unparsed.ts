import { globSync } from 'glob';
import { fileURLToPath } from 'node:url';

export const unclosed = globSync(fileURLToPath(new URL('./authored/[draft*.md', import.meta.url)));
