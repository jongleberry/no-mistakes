const config = { test: { globals: true, include: ["known/**/*.test.js"] } };
export default () => {
  for (const pattern of ["added/**/*.test.js"]) { config.test.include.push(pattern); }
  return config;
};
