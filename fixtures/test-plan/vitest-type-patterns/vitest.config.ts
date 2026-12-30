export default {
  test: {
    typecheck: { enabled: process.env.TYPES, exclude: getPatterns() },
    projects: [{ extends: true, test: { name: "labels", typecheck: { enabled: true } } }],
  },
};
