const config = { projects: [{ name: "web", testDir: "browser" }], reporter: ["list"], metadata: {} };
config.projects.forEach((project, index, list) => list.pop());
export default config;
