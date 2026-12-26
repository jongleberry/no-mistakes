export default {
  test: {
    coverage: { include: ["src/**"] },
    projects: [
      {
        test: {
          name: "types",
          typecheck: { enabled: true, include: ["src/*.test-d.ts"], exclude: ["src/skip.test-d.ts"] },
        },
      },
    ],
  },
};
