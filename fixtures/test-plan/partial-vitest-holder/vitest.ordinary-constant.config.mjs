const config = { test: { include: ["known/**/*.test.js"] } };
const label = "unit";
export default () => {
  console.log(label);
  return config;
};
