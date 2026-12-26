export default {
  name: "dune",
  testDir: "e2e",
  projects: [
    { name: "nest", testMatch: /nest\.setup\.ts$/ },
    { name: "gull", testMatch: ["**/gull.spec.ts", "**/*.setup.ts"], dependencies: ["nest"] },
  ],
};
