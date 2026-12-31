const config = { plugins: ["./initial"], env: {} };
Object.assign(config, { plugins: ["./extra"] });
module.exports = config;
