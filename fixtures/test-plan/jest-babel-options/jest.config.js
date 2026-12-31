module.exports = {
  roots: ["<rootDir>/pkg", "<rootDir>/skip"],
  transform: {
    "\\.ts$": "ts-jest",
    ".+": [require.resolve("babel-jest"), { rootMode: "upward-optional" }],
  },
  transformIgnorePatterns: ["/skip/"],
};
