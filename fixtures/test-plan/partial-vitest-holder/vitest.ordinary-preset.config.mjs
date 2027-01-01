const config = { test: { include: ["known/**/*.test.js"] } };
const preset = { verbose: true };
export default () => {
  const options = { ...preset };
  return config;
};
