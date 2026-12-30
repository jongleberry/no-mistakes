import * as api from './named';
export function lookup(key: keyof typeof api) { return api[key]; }
