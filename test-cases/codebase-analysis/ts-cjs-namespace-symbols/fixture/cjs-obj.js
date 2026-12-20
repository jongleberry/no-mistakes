exports.__esModule = true;
exports.droppedBefore = () => "before";

const dep = require("./dep");
const { alpha, beta: renamed } = require("./dep");
const direct = require("./dep").gamma;

function usedFn() {
  return dep.value + alpha + renamed + direct;
}

const deadConst = 42;

module.exports = {
  usedFn,
  deadConst,
  aliased: usedFn,
};
exports.droppedAfter = () => "after";
