export default {
  name: "desktop",
  testDir: "tests/desktop",
  testMatch: ["**/login.spec.ts", getMatcher()],
  testIgnore: "**/skip.spec.ts",
};
