export default {
  test: {
    coverage: { include: ["src/**"] },
    projects: [
      { extends: "./base.mjs", test: { name: "unit", include: ["src/*.unit.ts"] } },
    ],
  },
};
