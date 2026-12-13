function makeProjects() {
  const projects = [{ testDir: "browser" }];
  const [first] = { *[Symbol.iterator]() { yield projects.pop(); } };
  return projects;
}

export default { projects: makeProjects() };
