module.exports = (opts) => {
  const extra = process.env.EXTRA;
  return { setupFiles: [extra], ...opts };
};
