class Other {
  get count() {
    return 1;
  }
}
const other = new Other();
function makeProjects() {
  const projects = [{ test: { name: "plain", include: ["backend/good.test.mts"] } }];
  const count = other.count;
  return projects;
}
export default { test: { projects: makeProjects() } };
