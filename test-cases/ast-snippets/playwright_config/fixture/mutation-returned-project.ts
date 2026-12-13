const config = { projects: [{ testDir: "browser" }] };
const project = config.projects.at(0)!;
project.testDir = "desktop";
export default config;
