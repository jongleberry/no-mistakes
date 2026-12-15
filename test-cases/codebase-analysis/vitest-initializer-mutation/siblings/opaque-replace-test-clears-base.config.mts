declare function buildTest(): Record<string, unknown>;
const base = {
  test: {
    name: "unit",
    include: ["unit/**/*.test.mts"],
  },
};
function makeTest() {
  const extra = buildTest();
  return extra;
}
export default {
  test: {
    projects: [{ ...base, test: makeTest() }],
  },
};
