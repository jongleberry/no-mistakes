import { createRequire } from 'node:module';
const load = createRequire(import.meta.url);
console.log(load('../api.cjs').bound);
console.log(createRequire(import.meta.url)('../api.cjs').inline);
