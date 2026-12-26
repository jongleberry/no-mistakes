module.exports = { retries: 0 };
if (process.env.CI) module.exports = { retries: 2 };
