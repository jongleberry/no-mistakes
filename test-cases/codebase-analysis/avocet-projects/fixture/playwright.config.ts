const options = JSON.parse(process.env.AVOCET_OPTIONS ?? "{}");
export default {
  projects: [
    { name: "seed", testDir: "start", testMatch: "seed.spec.ts" },
    {
      ...options,
      name: "lagoon",
      testMatch: "lagoon.spec.ts",
      dependencies: ["seed"],
    },
    { name: "shore", testDir: "coast", testMatch: "shore.spec.ts" },
  ],
};
