export default {
  projects: [
    { name: "include", testDir: "included", testMatch: "**/case{1..3}.spec.ts" },
    { name: "ignore", testDir: "ignored", testIgnore: "**/case{1..3}.spec.ts" },
  ],
};
