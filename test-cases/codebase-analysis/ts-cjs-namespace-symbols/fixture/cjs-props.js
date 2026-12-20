exports.__esModule = true;
exports.stubbed = void 0;

const dep = require("./dep");

function usedFn() {
  return dep.value;
}

exports.named = () => "named";
exports.stubbed = usedFn;
exports.reexported = require("./dep").delta;
