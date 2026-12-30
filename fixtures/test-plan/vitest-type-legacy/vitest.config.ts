export default {
  test: {
    typecheck: { enabled: true },
    projects: [
      { extends: true, test: { name: "shared" } },
      { test: { name: "local" } },
      { extends: false, test: { name: "off" } },
    ],
  },
};
