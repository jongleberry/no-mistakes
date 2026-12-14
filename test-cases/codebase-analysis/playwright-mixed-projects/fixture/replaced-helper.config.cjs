function projects() { return [{ testDir: "browser" }]; }
function projects(directory) { return [{ testDir: "mobile" }]; }
module.exports = { projects: projects() };
