module.exports = function () {
const list = ["<rootDir>/known.js"];
list.push("<rootDir>/added.js");
return { setupFilesAfterEnv: list };
};
