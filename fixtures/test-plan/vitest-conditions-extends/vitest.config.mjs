export default {
  resolve: { conditions: ["foo"] },
  test: {
    projects: [
      {
        extends: process.env.INHERIT === "true",
        resolve: { conditions: ["bar"] },
        test: { name: "dynamic", include: ["use.test.js"] },
      },
    ],
  },
};
