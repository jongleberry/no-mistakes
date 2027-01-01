const config = { roots: ["<rootDir>/known"] };
function update() { config.roots.push("<rootDir>/added"); }
module.exports = () => {
  update();
  return config;
};
