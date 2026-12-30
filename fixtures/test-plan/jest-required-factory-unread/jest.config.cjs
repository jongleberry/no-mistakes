const make = require('./jest.base.cjs');
module.exports = make({
  setupFilesAfterEnv: ['<rootDir>/setup/after.js'],
});
