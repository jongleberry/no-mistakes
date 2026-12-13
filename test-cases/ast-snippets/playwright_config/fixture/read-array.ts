const config = { projects: [{ testDir: "browser" }] };
console.log(config.projects.at(0)?.name);
export default config;
