const overridden = {
  count: 1,
  get count() {
    return 2;
  },
};
function makeProjects() {
  const projects = [{ test: { name: "plain", include: ["backend/good.test.mts"] } }];
  const value = overridden.count;
  return projects;
}
export default { test: { projects: makeProjects() } };
