const defaults = { root: "./web", test: { root: "./apps" } };
const replacement = { test: { include: ["**/*.test.ts"] } };
export default { ...defaults, ...replacement };
