module.exports = (options) => {
  const base = { setupFiles: ['<rootDir>/setup/env.js'] };
  return Object.assign(base, options);
};
