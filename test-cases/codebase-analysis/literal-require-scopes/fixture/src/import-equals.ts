import price = require("./price");

export const checkout = (items: { cents: number }[]): number => price.total(items);
