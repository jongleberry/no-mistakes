export default {
  test: {
    projects: [
      { test: { name: "core", include: ["other.test.ts"] } },
      { test: { name: "web", include: ["sealed.test.ts", "direct.test.ts"] } },
    ],
  },
};
