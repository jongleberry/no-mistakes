class Other {
  get count() {
    throw new Error("unused");
  }
}
const other = {
  get count() {
    throw new Error("unused");
  },
};
const settings = { count: 1, helper() {} };
function makeProjects() {
  const count = settings.count;
  return [{ test: { name: "plain", include: ["backend/good.test.mts"] } }];
}
export default { test: { projects: makeProjects() } };
