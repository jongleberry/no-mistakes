function makeProjects() {
  const projects = [{ name: "browser", testDir: "browser" }];
  const count = projects.push({ name: "desktop", testDir: "desktop" });
  return projects;
}

export default { projects: makeProjects() };
