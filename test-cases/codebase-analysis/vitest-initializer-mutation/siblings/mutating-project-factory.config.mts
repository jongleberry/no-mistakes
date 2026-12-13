function makeProject() {
  const project = { test: { name: "plain", include: ["backend/good.test.mts"] } };
  const count = project.test.include.push("backend/good.mock.test.mts");
  return project;
}
export default { test: { projects: [makeProject()] } };
