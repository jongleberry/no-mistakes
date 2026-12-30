const config = { test: { include: ["known/**/*.test.js"] } };
export default () => {
  const plugins = []; plugins.push(react());
  return config;
};
