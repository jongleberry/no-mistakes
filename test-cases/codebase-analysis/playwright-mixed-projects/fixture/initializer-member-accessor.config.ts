const projects = [{ testDir: "browser" }];
const defaults = { get preset() { projects.push({ testDir: "desktop" }); return {}; } };
function makeProjects() {
  const options = { ...defaults.preset };
  return projects;
}
export default { projects: makeProjects() };
