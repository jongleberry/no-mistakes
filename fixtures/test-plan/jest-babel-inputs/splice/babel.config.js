const config = { plugins: ["./initial"], env: {} };
config.plugins.splice(0, 1, "./extra");
module.exports = config;
