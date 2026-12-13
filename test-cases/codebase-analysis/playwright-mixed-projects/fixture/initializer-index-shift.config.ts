const projects = [{ testDir: "browser" }];
const defaults = [...globalThis.presets, { retries: 1 }];
function makeProjects() {
  const options = { ...defaults["1"] };
  return projects;
}
export default { projects: makeProjects() };
