const defaults = { test: { root: "./apps" } };
const web = { root: "./web" };
export default { ...defaults, test: { projects: ["./a"] }, ...web };
