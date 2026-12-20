import { protectedRead } from '../loaders.mjs';

export function handler() {
  return protectedRead();
}
