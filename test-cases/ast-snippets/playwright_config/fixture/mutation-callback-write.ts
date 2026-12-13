const config = { projects: [{ name: "web", testDir: "browser" }], reporter: ["list"], metadata: {} };
config.projects.map(project => { project.testDir = "changed"; });
export default config;
