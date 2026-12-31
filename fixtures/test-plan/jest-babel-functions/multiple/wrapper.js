const { createTransformer } = require("babel-jest");
module.exports = createTransformer({ configFile: "./first.json" });
createTransformer({ configFile: "./second.json" });
