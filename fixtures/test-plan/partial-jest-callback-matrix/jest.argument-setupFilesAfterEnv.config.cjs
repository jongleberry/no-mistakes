const config = { setupFilesAfterEnv: ["<rootDir>/first.js"] };
function update(value) { value.setupFilesAfterEnv.push("<rootDir>/second.js"); }
module.exports = () => {
  update(config);
  return config;
};
