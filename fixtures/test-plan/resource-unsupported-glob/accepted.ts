import fastGlob from 'fast-glob';
import { glob, globSync } from 'glob';

export const closedClass = globSync('templates/[draft]*.txt');
export const forwardRange = globSync('templates/[a-z]*.txt');
export const closedBrace = glob('templates/{intro,outro}.txt');
export const noMatch = fastGlob.sync('templates/*.csv', { cwd: '.' });
export const literalBracket = globSync('templates/[[]draft*.txt');
