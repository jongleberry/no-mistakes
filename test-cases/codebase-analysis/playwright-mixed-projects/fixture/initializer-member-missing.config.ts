const projects = [{ testDir: "browser" }];
const defaults = { other: {} };
function makeProjects() {
  const options = { ...defaults.preset };
  return projects;
}
export default { projects: makeProjects() };
