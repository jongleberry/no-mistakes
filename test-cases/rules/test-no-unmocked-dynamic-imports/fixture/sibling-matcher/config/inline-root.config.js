const patterns = ["**/*.check.ts"];

// In an inline project `<rootDir>` is this config's folder, not the outer `rootDir`.
module.exports = {
  rootDir: "..",
  projects: [{ rootDir: "<rootDir>/../web", testMatch: patterns }],
};
