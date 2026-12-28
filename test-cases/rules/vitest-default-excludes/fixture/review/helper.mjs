export const budget = { testTimeout: 5000 };
export const project = { test: { exclude: [] } };
export const replacement = { projects: [{ test: { exclude: ['**/node_modules/**'] } }] };
var globs = [];
export const settings = { exclude: [...globs] };
