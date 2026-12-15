const key = Math.random() > 0.5 ? "testDir" : "other";
export default {
  get [key]() { return "other"; },
  testDir: "settled",
  testMatch: ["**/*.spec.ts"],
  testIgnore: [],
  projects: [{ name: "inherits" }],
};
