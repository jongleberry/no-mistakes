const config = { projects: [{ name: "web", testDir: "browser" }], reporter: ["list"], metadata: {} };
config.projects.forEach(project => expose(project));
export default config;
