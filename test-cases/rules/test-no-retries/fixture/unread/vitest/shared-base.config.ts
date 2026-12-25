// Only `test` is the config of Vitest. `ci` waits for a config that uses it.
export default { test: { retry: 0 }, ci: { retry: 2 } };
