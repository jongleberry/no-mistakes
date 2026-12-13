function makeProjects() {
  const projects = [{ testDir: "browser" }];
  const { missing = projects.pop() } = {};
  return projects;
}

export default { projects: makeProjects() };
