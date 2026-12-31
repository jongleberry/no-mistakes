const config = { plugins: ["./initial"] };
module.exports = config;
module.exports.plugins[0] = "./extra";
