const config = { test: { include: ["known/**/*.test.js"] } };
import path from "node:path";
export default () => {
  path.join("unit", "tests");
  return config;
};
