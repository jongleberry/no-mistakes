const key = globalThis.key;
const projects = [{ testDir: "browser" }];
const defaults = { [key]: {} };
function makeProjects() {
  const options = { ...defaults.preset };
  return projects;
}
export default { projects: makeProjects() };
