export default {
  name: "tablet",
  testDir: "tests/tablet",
  testMatch: ["**/login.spec.ts", getMatcher()],
  testIgnore: getIgnore(),
};
