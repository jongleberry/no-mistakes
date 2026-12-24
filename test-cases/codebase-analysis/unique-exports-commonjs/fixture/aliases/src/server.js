const settings = require('settings');
const util = require('util');

console.log(util.inspect(settings.load()));
