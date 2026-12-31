const config = { plugins: ["./initial"], env: {} };
delete config.plugins[0];
module.exports = config;
