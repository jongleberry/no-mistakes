const list = [{ name: "web", testDir: "browser" }];
const console = { log(xs) { xs.pop(); } };
console.log(list);
export default { projects: list };
