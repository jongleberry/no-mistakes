import { backgroundJob } from '../loaders.mjs';

export function handler() {
  return backgroundJob();
}
