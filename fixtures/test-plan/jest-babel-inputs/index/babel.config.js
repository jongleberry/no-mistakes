const config = { plugins: ["./initial"], env: {} };
config.plugins[0] = "./extra";
module.exports = config;
