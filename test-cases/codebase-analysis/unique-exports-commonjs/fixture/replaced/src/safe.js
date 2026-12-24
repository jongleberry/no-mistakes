const lib = require('./parse');
const { logged } = require('./logged');

lib.parse = logged(lib.parse);
exports.parse = lib.parse;
exports.stringify = lib.stringify;
