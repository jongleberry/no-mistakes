export default {
  test: {
    name: "group",
    typecheck: { enabled: true },
    projects: [
      { test: { name: "shared" } },
      { extends: false, test: { name: "off" } },
    ],
  },
};
