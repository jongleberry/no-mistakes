export default {
  test: {
    projects: [
      { test: { name: "labels", typecheck: { enabled: true }, globalSetup: getSetup() } },
    ],
  },
};
