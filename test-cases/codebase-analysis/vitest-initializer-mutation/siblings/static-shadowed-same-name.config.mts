const outer = {
  get count() {
    throw new Error("unused");
  },
};
const overridden = {
  get count() {
    throw new Error("unused");
  },
  count: 1,
};
function makeProjects() {
  const outer = { count: 2 };
  const localCount = outer.count;
  const dataCount = overridden.count;
  return [{ test: { name: "plain", include: ["backend/good.test.mts"] } }];
}
export default { test: { projects: makeProjects() } };
