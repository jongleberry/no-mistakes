function makeProjects() {
  const projects = [{ testDir: "browser" }];
  const [first = projects.pop()] = [];
  return projects;
}

export default { projects: makeProjects() };
