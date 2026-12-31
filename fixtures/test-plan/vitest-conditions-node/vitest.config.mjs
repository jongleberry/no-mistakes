export default {
  test: {
    browser: { enabled: true },
    projects: [
      {
        extends: true,
        test: { name: "inherited", environment: "node", include: ["inherited.test.js"] },
      },
      {
        extends: false,
        test: {
          name: "first",
          browser: { enabled: true },
          environment: "node",
          include: ["first.test.js"],
        },
      },
      {
        extends: false,
        test: {
          name: "last",
          environment: "node",
          browser: { enabled: true },
          include: ["last.test.js"],
        },
      },
      { extends: false, test: { name: "dom", environment: "jsdom", include: ["dom.test.js"] } },
      {
        extends: false,
        test: { name: "happy", environment: "happy-dom", include: ["happy.test.js"] },
      },
    ],
  },
};
