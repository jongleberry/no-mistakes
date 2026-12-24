const table = require('./table');

module.exports = (event) => table[event.name](event);
