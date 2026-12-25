module.exports = {
  roots: ["<rootDir>/../web"],
  testMatch: process.env.PATTERNS.split(","),
  setupFilesAfterEnv: ["<rootDir>/../jest.setup.js"],
};
