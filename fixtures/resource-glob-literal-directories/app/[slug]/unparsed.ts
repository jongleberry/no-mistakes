import { globSync } from 'glob';

export const unclosed = globSync(new URL('./authored/[draft*.md', import.meta.url));
