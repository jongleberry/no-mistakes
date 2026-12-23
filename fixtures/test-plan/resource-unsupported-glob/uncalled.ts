import { globSync } from 'glob';

function unused() {
  return globSync('templates/[draft*.txt');
}

export const count = 1;
