function makeProjects() {
  const projects: unknown[] = [];
  const count = projects.push({ test: { name: "mocks", include: ["backend/good.mock.test.mts"] } });
  return projects;
}
export default { test: { projects: makeProjects() } };
