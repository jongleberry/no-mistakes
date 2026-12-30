module.exports = function () {
const list = ["<rootDir>/known/**/*.test.js"];
list.push("<rootDir>/added/**/*.test.js");
return { testMatch: list };
};
