const nested = { root: "./apps" };
export default { test: { ...nested, root: undefined, projects: ["./a"] }, root: "./web" };
