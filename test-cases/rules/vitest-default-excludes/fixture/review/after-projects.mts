const budget = { testTimeout: 5000 };
export default {
  test: {
    projects: [
      { test: { exclude: [], ...budget, hookTimeout: 1 } },
      { test: { ...budget, exclude: ['**/.git/**'] } },
    ],
    ...budget,
  },
};
