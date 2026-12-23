import { globSync } from 'glob';
import { fileURLToPath } from 'node:url';

export const classed = globSync(fileURLToPath(new URL('./authored/[ab].md', import.meta.url)));
export const parent = globSync(fileURLToPath(new URL('../../shared/*.md', import.meta.url)));
export const braces = globSync(fileURLToPath(new URL('./authored/{c,d}.md', import.meta.url)));
