module.exports = function () {
const list = ["<rootDir>/known.js"];
list.push("<rootDir>/added.js");
return { globalSetup: list[1] };
};
