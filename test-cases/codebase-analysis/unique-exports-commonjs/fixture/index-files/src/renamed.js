const { formatDate: toIsoDate, formatYear: year } = require('./format');
const wholeModule = require('./format');

module.exports = {
  ...require('./strings'),
  formatDate: toIsoDate,
  formatYear: year,
  format: wholeModule,
};
