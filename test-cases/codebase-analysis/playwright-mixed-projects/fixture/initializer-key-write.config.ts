function makeProjects() {
  const projects = [{ testDir: "browser" }];
  const options = { [projects.pop().testDir]: true };
  return projects;
}

export default { projects: makeProjects() };
