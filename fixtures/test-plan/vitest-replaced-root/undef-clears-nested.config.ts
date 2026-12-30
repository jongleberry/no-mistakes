const nested = { root: "./apps" };
export default { root: "./web", test: { ...nested, root: undefined, projects: ["./a"] } };
