const config = { roots: ["<rootDir>/known"] };
function update(value) { value.roots.push("<rootDir>/added"); }
module.exports = () => {
  update(config);
  return config;
};
