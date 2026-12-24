const { repeated, duplicated } = require('./origin');

module.exports = { duplicated, duplicated: () => 2 };
exports = module.exports;
exports.repeated = repeated;
exports.repeated = () => 2;
