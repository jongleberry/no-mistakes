module.exports = {
  roots: ["<rootDir>/jest-tests"],
  moduleNameMapper: {
    "^@shared/(.*)$": "<rootDir>/src/mock/$1",
  },
};
