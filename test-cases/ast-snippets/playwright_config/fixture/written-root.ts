const base = { projects: [{ testDir: "desktop" }] };
const config = { ...base, name: "changed" };
config.projects = [{ testDir: "browser" }];
export default config;
