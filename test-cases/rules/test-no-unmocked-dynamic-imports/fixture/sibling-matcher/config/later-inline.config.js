const patterns = process.env.TEST_PATTERNS.split(",");

module.exports = {
  projects: [
    { rootDir: "<rootDir>/../mobile", testMatch: patterns },
    { rootDir: "<rootDir>/../web", testMatch: patterns },
  ],
};
