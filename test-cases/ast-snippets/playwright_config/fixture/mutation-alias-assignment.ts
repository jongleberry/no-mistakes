const profile = { projects: [{ testDir: "browser" }] };
let alias;
alias = profile.projects;
alias.length--;
export default { ...profile };
