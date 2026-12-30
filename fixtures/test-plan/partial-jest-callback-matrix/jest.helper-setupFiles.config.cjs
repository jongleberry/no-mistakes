const config = { setupFiles: ["<rootDir>/first.js"] };
function update() { config.setupFiles.push("<rootDir>/second.js"); }
module.exports = () => {
  update();
  return config;
};
