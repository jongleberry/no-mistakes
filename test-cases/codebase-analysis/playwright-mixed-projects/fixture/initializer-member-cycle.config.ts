const projects = [{ testDir: "browser" }];
const defaults = alias;
const alias = defaults;
function makeProjects() {
  const options = { ...defaults.preset };
  return projects;
}
export default { projects: makeProjects() };
