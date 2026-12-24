// The build output is not part of the checkout.
const dates = require('../dist/dates');
const prices = require('../dist/prices.js');

console.log(dates.format(new Date()), prices.format(10));
