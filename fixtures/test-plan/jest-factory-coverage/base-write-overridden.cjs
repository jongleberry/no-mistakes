const base = {};
Object.assign(base, { setupFiles: ["./setup/a.js"] });
base.moduleNameMapper = { "^a$": "<rootDir>/setup/a.js" };
module.exports = (o) => ({ ...base, ...o });
