const shared = (o) => ({ testMatch: ["<rootDir>/test/**/*.spec.js"] });
module.exports = { projects: [shared({ testMatch: ["**/none/*.js"] })] };
