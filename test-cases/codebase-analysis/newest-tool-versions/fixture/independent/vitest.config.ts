export default {
  test: {
    setupFiles: ["./setup.ts"],
    projects: [
      { extends: false, test: { name: "unit", setupFiles: ["./local.ts"] } },
      { test: { name: "named", extends: "./base.config.ts" } },
    ],
  },
}
