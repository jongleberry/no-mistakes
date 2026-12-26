const custom = { rootDir: ".", setupFilesAfterEnv: ["<rootDir>/jest.setup.js"] };

module.exports = async () => {
  const config = await load(custom);
  return config;
};
