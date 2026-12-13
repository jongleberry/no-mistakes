function makeProjects() {
  const projects = [{ testDir: "browser" }];
  const options = { [projects.pop().testDir]() {} };
  return projects;
}

export default { projects: makeProjects() };
