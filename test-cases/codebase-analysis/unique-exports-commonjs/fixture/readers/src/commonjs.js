const lib = require('./lib');
const { destructured, renamed: other, defaulted = () => 0, ...others } = require('./lib');
const { destructuredLater } = lib;
const alias = lib;
let cached;
let assigned;
let target;

function load() {
  const { lazy } = require('./lib');
  cached ??= require('./lib');
  ({ assigned, assignedAs: target } = require('./lib'));
  return [lazy(), assigned(), target(), late.member()];
}

console.log(lib.member(), lib['quoted'](), lib?.optional(), require('./lib').inline());
console.log(destructured(), other(), defaulted(), destructuredLater(), load());
console.log(cached.cached(), alias.aliased(), others.rested());

const late = require('./lib');
