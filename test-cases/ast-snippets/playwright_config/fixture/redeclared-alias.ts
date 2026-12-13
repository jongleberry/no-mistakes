const profile = { projects: [{ testDir: "browser" }] };
const other = { projects: [] };
var alias = profile;
alias.projects = [];
var alias = other;
export default { ...profile };
