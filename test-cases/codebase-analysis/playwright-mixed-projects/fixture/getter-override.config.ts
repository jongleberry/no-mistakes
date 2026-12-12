const inherited = { get projects() { return makeProjects("desktop"); } };
export default { ...inherited, projects: [{ name: "web", testDir: "browser" }] };
