const config = { projects: [{ testDir: "browser" }] };
function* objects(project) {
  yield project;
}
config.projects.map(objects);
export default config;
