export const timeouts = { testTimeout: 1000 } as const;
export const partial = { exclude: ['**/.git/**'] };
export const shared = { exclude: ['**/.git/**', '**/node_modules/**'] };
export const replacement = { test: { exclude: ['**/node_modules/**'] } };
export const changed = { testTimeout: 500 };
changed.testTimeout++;
