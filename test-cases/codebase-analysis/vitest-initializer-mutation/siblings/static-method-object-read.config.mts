const settings = { count: 1, helper() {} };
function makeProjects() {
  const count = settings.count;
  const bracket = settings["count"];
  const methodRef = settings.helper;
  const copy = { ...settings };
  const local = {
    retries: 1,
    clear() {},
    get unused() {
      throw new Error("unused");
    },
  };
  const localRetries = local.retries;
  return [{ test: { name: "plain", include: ["backend/good.test.mts"] } }];
}
export default { test: { projects: makeProjects() } };
