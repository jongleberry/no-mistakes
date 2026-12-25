const patterns = ["**/*.check.ts"];

module.exports = {
  projects: [
    { rootDir: "<rootDir>/../mobile", testMatch: patterns },
    { rootDir: "<rootDir>/../web", testMatch: patterns },
  ],
};
