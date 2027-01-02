const { createTransformer } = require("babel-jest");
module.exports = createTransformer({ configFile: "./own.json" });
