const settings = {
  count: 1,
  set other(_value: number) {
    throw new Error("unused");
  },
};
function makeProjects() {
  const count = settings.count;
  const copy = { ...settings };
  const overridden = {
    set value(_value: number) {
      throw new Error("unused");
    },
    value: 2,
  };
  const value = overridden.value;
  return [{ test: { name: "plain", include: ["backend/good.test.mts"] } }];
}
export default { test: { projects: makeProjects() } };
