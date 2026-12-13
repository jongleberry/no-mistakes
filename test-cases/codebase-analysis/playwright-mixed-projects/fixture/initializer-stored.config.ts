function makeProjects() {
  const projects = [{ testDir: "browser" }];
  const info = { count: projects.length };
  const count = info.count;
  const values = [projects["length"]];
  const first = values[0];
  return projects;
}

export default { projects: makeProjects() };
