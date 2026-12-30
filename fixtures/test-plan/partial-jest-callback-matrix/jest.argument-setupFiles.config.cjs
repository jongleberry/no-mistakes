const config = { setupFiles: ["<rootDir>/first.js"] };
function update(value) { value.setupFiles.push("<rootDir>/second.js"); }
module.exports = () => {
  update(config);
  return config;
};
