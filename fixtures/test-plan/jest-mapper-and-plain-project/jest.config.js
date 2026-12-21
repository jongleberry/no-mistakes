module.exports = {
  projects: [
    {
      displayName: "mapped",
      roots: ["<rootDir>/packages/mapped"],
      moduleNameMapper: {
        "^@shared/(.*)$": "<rootDir>/src/mock/$1",
      },
    },
    {
      displayName: "plain",
      roots: ["<rootDir>/packages/plain"],
    },
  ],
};
