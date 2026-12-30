const config = { roots: ["<rootDir>/known"] };
module.exports = () => {
  for (const value of [config]) { value.roots.push("<rootDir>/added"); }
  return config;
};
