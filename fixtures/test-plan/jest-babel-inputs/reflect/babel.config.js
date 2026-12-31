const config = { plugins: ["./initial"], env: {} };
Reflect.set(config, "plugins", ["./extra"]);
module.exports = config;
