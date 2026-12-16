function make(x?: string) { return [{ name: "web", testDir: "browser" }]; }
export default { get testDir() { return "other"; }, projects: make() };
