const make = function ({ x } = { x: 1 }) { return [{ name: "web", testDir: "browser" }]; };
export default { projects: make() };
