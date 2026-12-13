const makeProjects = function () {
  const projects = [{ test: { name: "plain", include: ["backend/good.test.mts"] } }];
  projects.push({ test: { name: "mocks", include: ["backend/good.mock.test.mts"] } });
  return projects;
};
export default { test: { projects: makeProjects() } };
