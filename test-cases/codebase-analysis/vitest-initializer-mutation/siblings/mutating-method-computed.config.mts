function makeProjects() {
  const projects = [{ test: { name: "plain", include: ["backend/good.test.mts"] } }];
  const local = {
    [projects.push({ test: { name: "mocks", include: ["backend/good.mock.test.mts"] } })]() {},
  };
  return projects;
}
export default { test: { projects: makeProjects() } };
