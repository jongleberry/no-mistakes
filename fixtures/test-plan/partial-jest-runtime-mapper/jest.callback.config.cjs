const map = {};
module.exports = () => {
  map["^alias$"] = "<rootDir>/added.js";
  return { moduleNameMapper: map };
};
