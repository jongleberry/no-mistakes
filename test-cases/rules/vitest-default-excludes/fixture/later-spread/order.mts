import { timeouts as budget, shared, partial, replacement, changed } from './shared.mjs';

const local = { exclude: ['**/node_modules/**'] };
const mutated = { exclude: ['**/.git/**'] };
mutated.exclude.push('**/node_modules/**');
let reassigned = {};
reassigned = { testTimeout: 100 };
export const projects = [
  { test: { exclude: [], ...budget } },
  { test: { exclude: [], ...shared } },
  { test: { ...shared, exclude: [], ...budget } },
  { test: { ...shared, ...partial, ...budget } },
  { test: { ...local } },
  { test: { exclude: [], ...mutated } },
  { test: { exclude: [], ...reassigned } },
  { test: { exclude: [], ...changed } },
  { test: { exclude: [], ...runtime() } },
  { test: { ...shared, ...runtime() } },
  { test: { ...runtime(), ...partial } },
  { test: { exclude: [] }, ...budget },
  { test: { exclude: [] }, ...replacement },
  { test: { exclude: [] }, ...runtime() },
  { test: { exclude: [] }, ...{ test: {} } },
  { test: { exclude: [], ...{ ...shared } } },
  { test: { exclude: [], ...{ exclude() {} } } },
  { test: { exclude: [], ...runtime(), ...shared } },
  { test: { exclude: [], ...runtime(), ...budget } },
];
export function factory(budget) {
  return { test: { exclude: [], ...budget } };
}
