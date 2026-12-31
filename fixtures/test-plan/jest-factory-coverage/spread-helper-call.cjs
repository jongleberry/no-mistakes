const shared = (opts) => ({ setupFiles: ["./setup/c.js"], ...opts });
module.exports = () => ({ testMatch: ["**/*.test.js"], ...shared({ displayName: "a" }) });
