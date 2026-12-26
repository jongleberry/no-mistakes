export default {
  name: "lagoon",
  testDir: "e2e",
  testIgnore: ["**/*.config.ts", "**/colours.ts"],
  use: { storageState: "amber.json" },
  projects: [
    { name: "ochre", testMatch: process.env.OCHRE_MATCH },
    { name: "sienna", testMatch: process.env.SIENNA_MATCH },
  ],
};
