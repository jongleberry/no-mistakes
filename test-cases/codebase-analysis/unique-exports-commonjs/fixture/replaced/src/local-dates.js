const dates = require('./dates');

Object.assign(dates, { format: (date) => date.toLocaleString() });
module.exports = { format: dates.format, today: dates.today };
