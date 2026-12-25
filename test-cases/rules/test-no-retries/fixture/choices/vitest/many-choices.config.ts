import { mergeConfig } from "vitest/config";

const { env } = process;

const base = { test: { retry: 3 } };
const orders = mergeConfig(base, env.ORDERS ? { test: { retry: 0 } } : {});
const invoices = mergeConfig(orders, env.INVOICES ? { test: { retry: 0 } } : {});
const receipts = mergeConfig(invoices, env.RECEIPTS ? { test: { retry: 0 } } : {});
const refunds = mergeConfig(receipts, env.REFUNDS ? { test: { retry: 0 } } : {});
const shipping = mergeConfig(refunds, env.SHIPPING ? { test: { retry: 0 } } : {});
const stock = mergeConfig(shipping, env.STOCK ? { test: { retry: 0 } } : {});

export default mergeConfig(stock, env.TAXES ? { test: { retry: 0 } } : {});
