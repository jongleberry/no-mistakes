const config = { plugins: ["./initial"], env: {} };
config["plugins"].unshift("./extra");
module.exports = config;
