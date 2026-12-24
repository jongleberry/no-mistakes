const { computed } = require('./origin');

exports.computed = computed;
exports[process.env.NAME] = () => 2;
