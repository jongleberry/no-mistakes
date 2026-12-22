const extraRegexes = [/never$/];
module.exports = {
  roots: ["<rootDir>/src"],
  testRegex: ["\\.test\\.js$", ...extraRegexes],
};
