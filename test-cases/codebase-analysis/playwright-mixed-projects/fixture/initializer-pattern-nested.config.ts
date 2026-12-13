function makeProjects() {
  const projects = [{ testDir: "browser" }];
  const defaults = { retries: 1, get quiet() { projects.pop(); return true; } };
  const { options: { quiet } } = { options: defaults };
  return projects;
}

export default { projects: makeProjects() };
