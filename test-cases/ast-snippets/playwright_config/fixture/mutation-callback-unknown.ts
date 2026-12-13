const config = { projects: [{ name: "web", testDir: "browser" }], reporter: ["list"], metadata: {} };
config.projects.filter(unknownCallback);
export default config;
