function makeConfig() {
  const projects = [{ test: { name: "plain", include: ["backend/good.test.mts"] } }];
  const count = projects.push({ test: { name: "mocks", include: ["backend/good.mock.test.mts"] } });
  return { test: { projects } };
}
export default { ...makeConfig() };
