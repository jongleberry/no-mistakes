const nextJest = require("next/jest");
const createJestConfig = nextJest({ dir: "./" });
const customConfig = { setupFilesAfterEnv: ["<rootDir>/jest.setup.js"] };

module.exports = async () => {
  const config = await createJestConfig(customConfig)();
  config.transformIgnorePatterns = ["/node_modules/(?!esm-lib)/"];
  return config;
};
