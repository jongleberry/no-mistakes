const parse = require('./parse');
const safe = require('./safe');
const dates = require('./dates');
const localDates = require('./local-dates');

console.log(parse.parse('{}'), safe.parse('{}'), parse.stringify({}), safe.stringify({}));
console.log(dates.format(dates.today()), localDates.format(localDates.today()));
