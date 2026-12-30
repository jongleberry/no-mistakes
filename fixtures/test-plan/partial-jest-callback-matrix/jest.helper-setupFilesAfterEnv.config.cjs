const config = { setupFilesAfterEnv: ["<rootDir>/first.js"] };
function update() { config.setupFilesAfterEnv.push("<rootDir>/second.js"); }
module.exports = () => {
  update();
  return config;
};
