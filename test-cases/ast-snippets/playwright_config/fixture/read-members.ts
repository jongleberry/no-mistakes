const config = { projects: [{ name: "web", testDir: "browser" }], reporter: ["list"], metadata: {} };
const { reporter: active } = config;
const alias = active;
alias.push("json");
const info = config.metadata;
info.projects = [];
export default config;
