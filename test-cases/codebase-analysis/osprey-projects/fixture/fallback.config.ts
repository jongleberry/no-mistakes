export default {
  projects: [
    {
      testDir: "start",
      name: "original",
      ...JSON.parse('{"name":"seed"}'),
      testMatch: /seed\.spec\.ts$/,
      dependencies: [],
    },
    { name: "bay", testDir: "coast", dependencies: ["seed"] },
    { name: "island", testDir: "shore" },
  ],
};
