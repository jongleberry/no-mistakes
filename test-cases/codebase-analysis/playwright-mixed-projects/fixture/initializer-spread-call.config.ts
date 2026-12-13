function makeProjects() {
  const projects = [...[{ testDir: "browser" }]];
  const copy = [...projects.splice(0)];
  return projects;
}

export default { projects: makeProjects() };
