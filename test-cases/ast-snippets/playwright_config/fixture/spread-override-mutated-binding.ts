const overrides = { testDir: "ci" };
const cfg = { projects: [{ testDir: "browser" }], ...overrides };
overrides.testDir = "later";
export default cfg;
