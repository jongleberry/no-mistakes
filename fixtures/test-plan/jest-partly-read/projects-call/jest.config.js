const config = { projects: ["<rootDir>/packages/*"] };

module.exports = withCoverage(config, { lines: 80 });
