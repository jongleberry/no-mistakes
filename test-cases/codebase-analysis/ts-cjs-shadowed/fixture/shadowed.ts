const exports = {};
exports.fake = 1;

const module = { exports: {} };
module.exports = { fake2: 2 };

function require(p: string) {
  return p;
}
export const r = require("./fake");

namespace Ns {
  export const Inner = 1;
}
import Alias = Ns.Inner;
export const aliasValue = Alias;
