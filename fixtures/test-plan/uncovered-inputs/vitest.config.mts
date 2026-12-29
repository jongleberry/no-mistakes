export default {
  test: {
    projects: [
      { test: { name: "storage", include: ["storage.test.ts"] } },
      { test: { name: "ui", include: ["ui.test.ts"] } },
    ],
  },
};
