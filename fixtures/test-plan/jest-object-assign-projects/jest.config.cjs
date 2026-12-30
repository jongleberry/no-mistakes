const base = require("./jest.base.cjs");
module.exports = Object.assign({}, base, {
  projects: [
    Object.assign({}, { displayName: "inline", testMatch: ["<rootDir>/inline/*.test.js"] }),
    "<rootDir>/pkg",
  ],
});
