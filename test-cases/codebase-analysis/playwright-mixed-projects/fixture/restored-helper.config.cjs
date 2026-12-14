function projects(directory) { return [{ testDir: directory }]; }
function projects() { return [{ testDir: "mobile" }]; }
module.exports = { projects: projects() };
