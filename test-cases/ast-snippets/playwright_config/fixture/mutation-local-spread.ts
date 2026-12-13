const config = { projects: [{ testDir: "browser" }] };
function use(...values) { values[0].projects = []; }
use(...config.projects);
export default config;
