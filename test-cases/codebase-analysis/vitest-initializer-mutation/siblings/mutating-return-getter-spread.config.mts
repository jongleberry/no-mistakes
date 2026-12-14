const mockProject = { test: { name: "mocks", include: ["backend/good.mock.test.mts"] } };
function makeConfig() {
  const projects = [{ test: { name: "plain", include: ["backend/good.test.mts"] } }];
  const extras = {
    get marker() {
      projects.push(mockProject);
      return true;
    },
  };
  return { ...extras, test: { projects } };
}
export default { ...makeConfig() };
