const config = { projects: [{ testDir: "browser" }] };
function* paths(project) {
  yield project.testDir;
}
config.projects.map(paths);
config.projects.map(function* (project) { yield project.testDir; });
export default config;
