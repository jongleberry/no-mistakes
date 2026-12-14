const base = { projects: [{ testDir: "browser" }] };
const config = { ...base };
base.projects[0].testDir = "desktop";
export default config;
