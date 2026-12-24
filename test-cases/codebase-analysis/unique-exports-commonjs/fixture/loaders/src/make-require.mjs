import { createRequire } from 'node:module';

export const makeRequire = (url) => createRequire(url);
