import { globSync } from 'glob';

export const classed = globSync(new URL('./authored/[ab].md', import.meta.url));
export const parent = globSync(new URL('../../shared/*.md', import.meta.url));
export const braces = globSync(new URL('./authored/{c,d}.md', import.meta.url));
