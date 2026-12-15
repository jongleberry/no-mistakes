const { inspect } = require('./pkg-dir');

const config = { projects: [{ name: 'chromium', testDir: './tests' }] };
inspect(config);

module.exports = config;
