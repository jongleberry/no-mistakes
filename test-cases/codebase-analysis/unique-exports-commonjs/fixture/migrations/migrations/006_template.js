exports.shorthands = undefined;

exports.setup = function () {};
exports.up = (pgm) => pgm.sql('select 1');
exports.down = () => {};
exports._meta = { version: 1 };
