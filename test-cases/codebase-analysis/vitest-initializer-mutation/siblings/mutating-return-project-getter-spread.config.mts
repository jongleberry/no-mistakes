function makeProjects() {
  const projects = [{ test: { name: "plain", include: ["backend/good.test.mts"] } }];
  const extras = {
    get marker() {
      projects.push({ test: { name: "mocks", include: ["backend/good.mock.test.mts"] } });
      return true;
    },
  };
  return [{ ...extras, test: { name: "plain", include: ["backend/good.test.mts"] } }];
}
export default { test: { projects: makeProjects() } };
