export default {
  ...(process.env.CI ? { ...{ retries: 2 } } : { get timeout() { return 5; } }),
};
