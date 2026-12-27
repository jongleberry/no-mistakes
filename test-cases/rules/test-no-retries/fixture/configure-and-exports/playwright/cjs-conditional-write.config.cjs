module.exports = { workers: 1, retries: 2 };
if (process.env.CI) module.exports.workers = 2;
if (process.env.CI) module.exports.retries = 0;
