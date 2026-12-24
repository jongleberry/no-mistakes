import prices = require('../../shared/price');

export const total = (net: number) => prices.price(net);
