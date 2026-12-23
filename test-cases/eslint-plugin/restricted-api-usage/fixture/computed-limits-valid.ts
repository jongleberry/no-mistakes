const load = require;

export function lookAlikes(name: string) {
  module.require(name);
  require.call(null, name);
  require.resolve(name);
  return load(name);
}
