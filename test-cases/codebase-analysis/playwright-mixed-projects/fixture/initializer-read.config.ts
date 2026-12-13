function makeProjects() {
  const projects = [{ testDir: "browser" }];
  const info = { ...projects["0"], count: projects.length };
  return projects;
}

export default { projects: makeProjects() };
