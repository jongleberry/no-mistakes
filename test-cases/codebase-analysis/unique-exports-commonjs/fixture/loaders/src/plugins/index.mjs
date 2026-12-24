import { makeRequire } from '../make-require.mjs';

const require = makeRequire(import.meta.url);

export const plugins = [require('./bold'), require('./italic')];
