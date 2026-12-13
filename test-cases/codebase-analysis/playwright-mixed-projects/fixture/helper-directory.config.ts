function options() { return { testDir: "mobile" }; }
export default { projects: [{ testDir: "browser", ...options() }] };
