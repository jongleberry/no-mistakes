module.exports = async () => ({
  projects: ["<rootDir>/packages/api", await createJestConfig({ displayName: "web" })()],
});
