function makeProjects() {
  const projects = [{ testDir: "browser" }];
  const defaults = { retries: 1, get quiet() { projects.pop(); return true; } };
  const retries = defaults.retries;
  return projects;
}

export default { projects: makeProjects() };
