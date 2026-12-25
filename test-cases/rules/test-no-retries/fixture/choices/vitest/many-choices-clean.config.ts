import { mergeConfig } from "vitest/config";

const { env } = process;

const base = { test: { retry: 3 } };
const orders = mergeConfig(base, env.ORDERS ? { test: { retry: 3 } } : {});
const invoices = mergeConfig(orders, env.INVOICES ? { test: { retry: 3 } } : {});
const receipts = mergeConfig(invoices, env.RECEIPTS ? { test: { retry: 3 } } : {});
const refunds = mergeConfig(receipts, env.REFUNDS ? { test: { retry: 3 } } : {});
const shipping = mergeConfig(refunds, env.SHIPPING ? { test: { retry: 3 } } : {});
const stock = mergeConfig(shipping, env.STOCK ? { test: { retry: 3 } } : {});
const taxes = mergeConfig(stock, env.TAXES ? { test: { retry: 3 } } : {});

export default mergeConfig(taxes, { test: { retry: 0 } });
