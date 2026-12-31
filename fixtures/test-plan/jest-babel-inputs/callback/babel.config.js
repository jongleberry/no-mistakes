const config = { plugins: ["./initial"], env: {} };
[true].forEach(() => config.plugins.push("./extra"));
module.exports = config;
