import { project, budget } from './helper.mjs';

export function factory() {
  return { ...project };
}

export function unrelated() {
  return { ...budget };
}

const local = { test: { exclude: [] } };
export function localFactory() {
  return { ...local };
}
