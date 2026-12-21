module.exports = {
  projects: [
    {
      displayName: "alpha",
      roots: ["<rootDir>/packages/alpha"],
      setupFiles: ["<rootDir>/shared/setup.ts"],
      moduleNameMapper: {
        "^@env/(.*)$": "<rootDir>/packages/alpha/env/$1",
      },
    },
    {
      displayName: "beta",
      roots: ["<rootDir>/packages/beta"],
      setupFiles: ["<rootDir>/shared/setup.ts"],
      moduleNameMapper: {
        "^@env/(.*)$": "<rootDir>/packages/beta/env/$1",
      },
    },
    {
      displayName: "gamma",
      roots: ["<rootDir>/packages/gamma"],
      setupFiles: ["<rootDir>/shared/setup.ts"],
    },
  ],
};
