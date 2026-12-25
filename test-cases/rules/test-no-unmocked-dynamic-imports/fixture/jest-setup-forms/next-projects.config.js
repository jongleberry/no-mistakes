const createJestConfig = require("next/jest")({ dir: "./" });
const webConfig = { setupFilesAfterEnv: ["<rootDir>/jest.setup.js"] };

module.exports = async () => ({ projects: [await createJestConfig(webConfig)()] });
