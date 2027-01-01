const config = { setupFiles: ["<rootDir>/known.js"] };
function append(options) { options.setupFiles.push("<rootDir>/added.js"); }
module.exports = () => {
  append(config);
  return config;
};
