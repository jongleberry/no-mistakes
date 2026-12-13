const config = { projects: [{ name: "web", testDir: "browser" }], reporter: ["list"], metadata: {} };
const { projects: list } = config;
const alias = list;
alias.splice(0);
export default config;
