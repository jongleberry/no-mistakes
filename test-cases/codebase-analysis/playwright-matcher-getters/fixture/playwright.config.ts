const projects = [
  {
    name: "desktop",
    testDir: "tests",
    get testMatch() {
      return "**/*.pw.ts";
    },
    get testIgnore() {
      return "**/draft/**";
    },
  },
];
export default { projects };
