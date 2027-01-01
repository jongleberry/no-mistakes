const config = { test: { include: ["known/**/*.test.js"] } };
export default () => {
  const isCI = !!process.env.CI;
  return config;
};
