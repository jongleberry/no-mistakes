import { globSync } from 'glob';
import { fileURLToPath } from 'node:url';

export const posts = globSync(fileURLToPath(new URL('./posts/*.md', import.meta.url)));
