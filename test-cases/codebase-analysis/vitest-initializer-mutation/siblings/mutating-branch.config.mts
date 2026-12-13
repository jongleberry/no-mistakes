function makeProjects() {
  if (process.env.CI) {
    return [{ test: { name: "mocks", include: ["backend/good.mock.test.mts"] } }];
  }
  return [{ test: { name: "plain", include: ["backend/good.test.mts"] } }];
}
export default { test: { projects: makeProjects() } };
