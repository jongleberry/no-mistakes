module.exports = { test: { retry: 0 } };
if (process.env.CI) module.exports.test.retry = 2;
