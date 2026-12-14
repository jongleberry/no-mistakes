const base = { projects: [{ testDir: "browser" }] };
const config = { ...base };
base.projects.push({ testDir: "extra" });
export default config;
