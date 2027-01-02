module.exports = {
  projects: [
    {
      displayName: "dom",
      preset: "./shared-preset.cjs",
      testMatch: ["<rootDir>/packages/app/dom.test.js"],
    },
    {
      displayName: "node-win",
      preset: "./shared-preset.cjs",
      testEnvironment: "node",
      testMatch: ["<rootDir>/packages/app/node.test.js"],
    },
  ],
};
