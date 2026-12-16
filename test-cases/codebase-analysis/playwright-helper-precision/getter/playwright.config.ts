const obj = { get x() { return 1; }, y: 2 };
function make() { const v = obj.y; return [{ name: "web", testDir: "browser" }]; }
export default { projects: make() };
