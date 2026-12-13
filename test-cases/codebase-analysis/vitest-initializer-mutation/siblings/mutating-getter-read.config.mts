const trap = {
  get trigger() {
    return 1;
  },
};
function makeProjects() {
  const projects = [{ test: { name: "plain", include: ["backend/good.test.mts"] } }];
  const value = trap.trigger;
  return projects;
}
export default { test: { projects: makeProjects() } };
