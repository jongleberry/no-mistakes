const config = { plugins: ["./initial"] };
module.exports = config;
Array.prototype.push.call(config.plugins, "./extra");
