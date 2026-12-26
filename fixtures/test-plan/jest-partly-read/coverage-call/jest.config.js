const config = { moduleNameMapper: { "^@app/(.*)$": "<rootDir>/src/$1" } };

module.exports = withCoverage(config, { lines: 80 });
