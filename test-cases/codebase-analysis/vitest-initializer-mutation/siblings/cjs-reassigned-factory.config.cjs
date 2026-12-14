let makeProjects = require("./cjs-named-projects-helper.mjs").makeProjects;
makeProjects = require("./cjs-named-projects-helper.mjs").makeOther;
module.exports = { test: { projects: makeProjects() } };
