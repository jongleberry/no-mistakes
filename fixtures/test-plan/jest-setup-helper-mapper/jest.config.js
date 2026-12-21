module.exports = {
  setupFiles: ["<rootDir>/setup/init.ts"],
  moduleNameMapper: {
    "^@shared/(.*)$": "<rootDir>/src/mock/$1",
  },
};
