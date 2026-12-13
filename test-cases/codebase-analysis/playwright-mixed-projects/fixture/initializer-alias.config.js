const makeProjects = () => {
  const projects = [{ testDir: "browser" }];
  const alias = projects;
  const count = alias["push"]({ testDir: "desktop" });
  return projects;
};

export default { projects: makeProjects() };
