function makeProjects(flag: boolean) {
  return flag
    ? [{ test: { name: "plain", include: ["backend/good.test.mts"] } }]
    : [];
}
export default { test: { projects: makeProjects(true) } };
