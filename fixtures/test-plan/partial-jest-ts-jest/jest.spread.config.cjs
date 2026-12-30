const { pathsToModuleNameMapper } = require('ts-jest');
const { compilerOptions } = require('./tsconfig.json');

module.exports = {
  preset: 'ts-jest',
  testMatch: ['<rootDir>/src/**/*.test.ts'],
  moduleNameMapper: { '^literal$': '<rootDir>/src/m8.ts', ...pathsToModuleNameMapper(compilerOptions.paths, { prefix: '<rootDir>/' }) },
};
