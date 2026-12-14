function makeProjects() {
  const projects = [{ test: { name: "plain", include: ["backend/good.test.mts"] } }];
  const trap = {
    get count() {
      projects.push({ test: { name: "mocks", include: ["backend/good.mock.test.mts"] } });
      return 1;
    },
    set count(_value: number) {},
  };
  const count = trap.count;
  return projects;
}
export default { test: { projects: makeProjects() } };
