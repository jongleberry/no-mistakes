exports.__esModule = true;
exports.stubbed = void 0;

const dep = require("./dep");
const { alpha, beta: renamed } = require("./dep");
const direct = require("./dep").gamma;

function usedFn() {
  return dep.value + alpha + renamed + direct;
}

const deadConst = 42;

exports.named = () => "named";
exports.stubbed = usedFn;
exports.reexported = require("./dep").delta;
module.exports = {
  usedFn,
  deadConst,
  aliased: usedFn,
};
