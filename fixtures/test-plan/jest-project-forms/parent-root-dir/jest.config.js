// Inline `rootDir`s start at this folder; the inherited `globalSetup` starts at `src`.
module.exports = {
  rootDir: "src",
  globalSetup: "<rootDir>/setup.js",
  projects: [
    { displayName: "a", rootDir: "packages/a" },
    { displayName: "b", rootDir: "packages/b" },
  ],
};
