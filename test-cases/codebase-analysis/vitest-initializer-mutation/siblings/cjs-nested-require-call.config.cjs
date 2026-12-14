const makeProjects = require("./cjs-nested-require-helper.mjs").browser.makeProjects;
module.exports = { test: { projects: makeProjects() } };
