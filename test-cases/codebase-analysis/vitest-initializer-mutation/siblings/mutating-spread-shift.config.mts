const base = [{ test: { name: "plain", include: ["backend/good.test.mts"] } }];
function makeProjects() {
  const arr = [...base, { test: { name: "mocks", include: ["backend/good.mock.test.mts"] } }];
  const copy = { ...arr[1] };
  return base;
}
export default { test: { projects: makeProjects() } };
