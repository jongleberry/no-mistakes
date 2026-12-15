const projects = [{ test: { name: "plain", include: ["backend/good.test.mts"] } }];
let settings: { count: number } = { count: 1 };
settings = {
  get count() {
    projects.push({ test: { name: "mocks", include: ["backend/good.mock.test.mts"] } });
    return 2;
  },
};
function makeProjects() {
  const count = settings.count;
  return projects;
}
export default { test: { projects: makeProjects() } };
