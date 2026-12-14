const settings = {
  count: 1,
  get boom() {
    throw new Error("unused");
  },
};
function makeProjects() {
  const count = settings.count;
  const bracket = settings["count"];
  return [{ test: { name: "plain", include: ["backend/good.test.mts"] } }];
}
export default { test: { projects: makeProjects() } };
