const config = { plugins: ["./initial"], env: {} };
Object.defineProperty(config, "plugins", { value: ["./extra"] });
module.exports = config;
