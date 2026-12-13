export default {
  name: "desktop",
  testDir: "tests/desktop",
  testMatch: ["**/login.spec.ts", "**/smoke/*.spec.ts", getMatcher()],
  testIgnore: "**/skip.spec.ts",
};
