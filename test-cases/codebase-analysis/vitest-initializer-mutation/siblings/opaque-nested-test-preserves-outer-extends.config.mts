declare function makeOptions(): Record<string, unknown>;
export default {
  test: {
    setupFiles: ["./setup.mts"],
    projects: [
      {
        extends: true,
        test: {
          ...makeOptions(),
          name: "unit",
          include: ["backend/good.test.mts"],
        },
      },
    ],
  },
};
