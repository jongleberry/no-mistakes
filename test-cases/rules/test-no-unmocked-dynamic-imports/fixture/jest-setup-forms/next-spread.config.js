const createJestConfig = require("next/jest")({ dir: "./" });
const customConfig = { setupFilesAfterEnv: ["<rootDir>/jest.setup.js"] };

module.exports = async () => ({
  ...(await createJestConfig(customConfig)()),
  transformIgnorePatterns: ["/node_modules/(?!esm-lib)/"],
});
