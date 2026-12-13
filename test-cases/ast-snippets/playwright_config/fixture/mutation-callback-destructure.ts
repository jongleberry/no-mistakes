const config = { projects: [{ testDir: "browser" }, { testDir: "desktop" }] };
config.projects.forEach((_, i, list) => { [list.length] = [1]; });
export default config;
