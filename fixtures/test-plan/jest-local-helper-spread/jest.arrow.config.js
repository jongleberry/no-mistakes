const shared = (o) => ({ testMatch: ["<rootDir>/test/**/*.spec.js"] });
module.exports = () => ({ ...shared({ testMatch: ["<rootDir>/src/*.test.js"] }) });
