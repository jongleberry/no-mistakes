const config = { test: { include: ["known/**/*.test.js"] } };
export default () => {
  loadEnv(mode, process.cwd());
  return config;
};
