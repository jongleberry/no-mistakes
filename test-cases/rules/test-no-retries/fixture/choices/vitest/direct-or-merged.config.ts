import { mergeConfig } from "vitest/config";

const { env } = process;

const base = { test: { retry: 2 } };

const first = mergeConfig(base, env.ORDERS ? { test: { retry: 0 } } : {});
const second = mergeConfig(first, env.INVOICES ? {} : {});
const third = mergeConfig(second, env.RECEIPTS ? {} : {});
const fourth = mergeConfig(third, env.REFUNDS ? {} : {});
const fifth = mergeConfig(fourth, env.SHIPPING ? {} : {});
const sixth = mergeConfig(fifth, env.STOCK ? {} : {});

export default env.DIRECT ? base : mergeConfig(sixth, env.TAXES ? {} : {});
