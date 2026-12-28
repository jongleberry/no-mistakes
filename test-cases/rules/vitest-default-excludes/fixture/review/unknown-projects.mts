export default {
  test: {
    projects: [
      { test: { exclude: [] } },
      { test: { exclude: ['**/.git/**', '**/node_modules/**'] } },
    ],
    ...settings(),
  },
};
