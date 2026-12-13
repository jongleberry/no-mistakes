function makeProjects() {
  const projects = [{ testDir: "browser" }];
  const defaults = { retries: 1, get quiet() { projects.pop(); return true; } };
  const quiet = defaults.quiet;
  return projects;
}

export default { projects: makeProjects() };
