const defaults = { [`projects`]: [{ testDir: process.env.DIR ?? "legacy" }] };
export default { ...defaults, projects: [{ name: "browser", testDir: "browser" }] };
