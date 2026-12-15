const key = Math.random() > 0.5 ? "testDir" : "other";
export default {
  testDir: "root",
  projects: [
    {
      name: "settled",
      get [key]() { return "other"; },
      testDir: "settled",
      testMatch: ["**/*.spec.ts"],
      testIgnore: [],
    },
  ],
};
