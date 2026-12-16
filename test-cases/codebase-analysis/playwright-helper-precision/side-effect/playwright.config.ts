const list = [{ name: "web", testDir: "browser" }];
function make(x = list.pop()) { return list; }
export default { projects: make() };
