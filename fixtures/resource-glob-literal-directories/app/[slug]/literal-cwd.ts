import { globSync } from 'glob';

export const posts = globSync('posts/*.md', { cwd: 'app/[user-id]' });
