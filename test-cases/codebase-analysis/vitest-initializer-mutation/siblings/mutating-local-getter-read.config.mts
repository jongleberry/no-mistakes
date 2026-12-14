function makeProjects() {
  const projects = [{ test: { name: "plain", include: ["backend/good.test.mts"] } }];
  const local = {
    retries: 1,
    get boom() {
      projects.push({ test: { name: "mocks", include: ["backend/good.mock.test.mts"] } });
      return 1;
    },
  };
  const value = local.boom;
  return projects;
}
export default { test: { projects: makeProjects() } };
