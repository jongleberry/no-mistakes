const defaults = { retries: 1 };

function makeProjects() {
  const projects = [{ testDir: "browser" }];
  const copy = [...projects];
  const info = { ...defaults, count: projects.length };
  return projects;
}

export default { projects: makeProjects() };
