const defaults = { retries: 1, get quiet() { throw new Error("unused"); } };
function makeProjects() {
  const projects = [{ testDir: "browser" }];
  const retries = defaults.retries;
  const alias = defaults;
  const options = { retries: alias["retries"] };
  return projects;
}

export default { projects: makeProjects() };
