const key = globalThis.key;
const projects = [{ testDir: "browser" }];
const defaults = [{ retries: 1 }];
function makeProjects() {
  const options = { ...defaults[key] };
  return projects;
}
export default { projects: makeProjects() };
