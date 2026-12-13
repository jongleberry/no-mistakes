function makeProjects() {
  const projects = [{ testDir: "browser" }];
  const defaults = { retries: 1, clear() { projects.pop(); } };
  const copy = { ...defaults };
  return projects;
}

export default { projects: makeProjects() };
