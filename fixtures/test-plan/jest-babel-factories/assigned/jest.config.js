const config = { transform: { ".+": "other" }, transformIgnorePatterns: [".+"] };
config.transform = { ".+": "<rootDir>/wrapper.js" };
config.transformIgnorePatterns = [];
module.exports = config;
module.exports.preset = "./preset.js";
