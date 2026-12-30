const config = { test: { include: ["known/**/*.test.js"] } };
export default () => {
  console.log(process.env.CI);
  return config;
};
