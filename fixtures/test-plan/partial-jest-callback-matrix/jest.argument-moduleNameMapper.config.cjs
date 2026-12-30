const config = { moduleNameMapper: { "^first$": "<rootDir>/first.js" } };
function update(value) { value.moduleNameMapper = { "^second$": "<rootDir>/second.js" }; }
module.exports = () => {
  update(config);
  return config;
};
