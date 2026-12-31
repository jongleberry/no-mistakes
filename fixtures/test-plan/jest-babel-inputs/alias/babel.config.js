const config = { plugins: ["./initial"], env: {} };
const list = config.plugins;
list.fill("./extra");
module.exports = config;
