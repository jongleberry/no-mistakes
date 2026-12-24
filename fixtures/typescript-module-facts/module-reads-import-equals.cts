import prices = require("./prices");
import type types = require("./types");
import Local = prices.Nested;

export const rate = require("./prices").tax;
export const all = [prices, Local];
export type Money = types.Money;
