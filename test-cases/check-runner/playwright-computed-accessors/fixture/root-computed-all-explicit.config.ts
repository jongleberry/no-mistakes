const key = Math.random() > 0.5 ? "testDir" : "other";
export default {
  get [key]() { return "other"; },
  projects: [
    { name: "sibling", testDir: "sibling", testMatch: ["**/*.spec.ts"], testIgnore: [] },
  ],
};
