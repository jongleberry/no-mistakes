import fastGlob from 'fast-glob';
import { glob, globSync } from 'glob';

export const unclosedClass = globSync('templates/[draft*.txt');
export const reversedRange = globSync('templates/[z-a]*.txt');
export const unclosedBrace = glob('templates/{intro,outro.txt');
export const unopenedBrace = fastGlob.sync('templates/intro}.txt', { cwd: '.' });
export const escapedBracket = globSync('templates/\\[draft*.txt');
