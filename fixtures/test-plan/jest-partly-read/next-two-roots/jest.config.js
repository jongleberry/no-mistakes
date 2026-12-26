const createJestConfig = require("next/jest")({ dir: "./" });

module.exports = async () => {
  const web = await createJestConfig({ rootDir: "web" })();
  const api = await createJestConfig({ rootDir: "api" })();
  return { projects: [web, api] };
};
