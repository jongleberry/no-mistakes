const config = { projects: [{ testDir: "browser" }] };
let inspect = project => console.log(project.name);
inspect = project => { project.testDir = "desktop"; };
config.projects.forEach(inspect);
export default config;
