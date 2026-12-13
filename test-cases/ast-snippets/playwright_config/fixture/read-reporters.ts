const config = { projects: [{ testDir: "browser" }], reporter: ["list"] };
const reporters = config.reporter;
reporters.push("html");
export default config;
