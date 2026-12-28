import { replacement } from './helper.mjs';
const local = { projects: [{ test: { exclude: ['**/.git/**', '**/node_modules/**'] } }] };
export default { test: { ...replacement, ...local } };
