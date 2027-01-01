const config = { moduleNameMapper: { "^first$": "<rootDir>/first.js" } };
function update() { config.moduleNameMapper = { "^second$": "<rootDir>/second.js" }; }
module.exports = () => {
  update();
  return config;
};
