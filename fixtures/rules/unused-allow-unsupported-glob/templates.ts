import { globSync } from 'glob';

export const templates = globSync('templates/[draft*.txt');
