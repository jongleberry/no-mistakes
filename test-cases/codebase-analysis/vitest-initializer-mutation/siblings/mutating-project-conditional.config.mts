function makeProject() {
  const project = { test: { name: "plain", include: ["backend/good.test.mts"] } };
  const count = project.test.include.push("backend/good.mock.test.mts");
  return process.env.CI
    ? project
    : { test: { name: "mocks", include: ["backend/good.mock.test.mts"] } };
}
export default { test: { projects: [makeProject()] } };
