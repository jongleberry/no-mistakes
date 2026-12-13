import { createRequire } from 'node:module';
import { caption as text } from './captions';

function read(require) {
  const loader = require;
  const load = loader;
  return load(`./captions.ts`).caption('kiln.banner');
}

export function banner() {
  return [text('glaze'), read(createRequire(__filename))];
}
