const defaults = { get testDir() { return "mobile"; } };
export default { projects: [{ name: "mobile", testDir: "old", ...defaults }] };
