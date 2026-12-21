module.exports = {
  projects: [
    {
      displayName: "alpha",
      roots: ["<rootDir>/packages/alpha"],
      moduleNameMapper: {
        "^@h$": "<rootDir>/helpers/h.ts",
        "^@env/(.*)$": "<rootDir>/packages/alpha/env/$1",
      },
    },
    {
      displayName: "beta",
      roots: ["<rootDir>/packages/beta"],
      moduleNameMapper: {
        "^@h$": "<rootDir>/helpers/h.ts",
      },
    },
  ],
};
