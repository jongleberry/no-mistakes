const shared = (o) => ({ testMatch: ["<rootDir>/test/**/*.spec.js"] });
module.exports = () => ({ ...shared({ testMatch: ["**/none/*.js"] }) });
