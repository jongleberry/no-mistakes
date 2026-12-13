const shared = { test: { name: "plain", include: ["backend/good.test.mts"] } };
function makeProjects() {
  type Project = typeof shared;
  interface Unused { flag: boolean }
  function helper() { return 1; }
  ;
  const base = [shared];
  const count = base.length;
  const nested = { ...shared };
  const nestedCopy = { ...nested };
  const first = { ...base[0] };
  const testObj = { ...base[0]["test"] };
  const sparse = [, base[0]];
  const flags = (count > 0 ? true : false) && (!false || true);
  const label = `count-${count}`;
  const clone = [...base];
  return [...clone, { test: { name: "mocks", include: ["backend/good.mock.test.mts"] } }];
}
export default { test: { projects: makeProjects() } };
