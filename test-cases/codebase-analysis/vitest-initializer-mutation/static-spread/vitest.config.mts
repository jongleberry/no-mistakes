function makeProjects() {
  const base = [{ test: { name: "plain", include: ["backend/good.test.mts"] } }];
  const count = base.length;
  const copy = { ...base[0] };
  const clone = [...base];
  return [...clone, { test: { name: "mocks", include: ["backend/good.mock.test.mts"] } }];
}
export default { test: { projects: makeProjects() } };
