const base = { setupFiles: ["<rootDir>/setup/e.js"] };
if (process.env.CI) {
  Object.assign(base, { setupFilesAfterEnv: ["<rootDir>/setup/ci.js"] });
}
module.exports = base;
