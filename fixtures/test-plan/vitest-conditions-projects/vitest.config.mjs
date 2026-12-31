export default {
  test: {
    projects: [
      {
        resolve: { conditions: ["custom"] },
        test: { name: "server", include: ["**/server.test.js", "**/shared.test.js"] },
      },
      {
        ssr: { resolve: { conditions: ["worker"] } },
        test: { name: "client", include: ["**/client.test.js", "**/shared.test.js"] },
      },
      {
        resolve: { conditions: process.env.FLAGS?.split(",") },
        test: { name: "opaque", include: ["**/opaque.test.js"] },
      },
      {
        test: { name: "mode", browser: { enabled: true }, include: ["**/mode.test.js"] },
      },
    ],
  },
};
