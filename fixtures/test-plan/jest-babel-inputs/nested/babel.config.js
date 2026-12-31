const config = { plugins: ["./initial"], env: {} };
config.env.test = { plugins: ["./extra"] };
module.exports = config;
