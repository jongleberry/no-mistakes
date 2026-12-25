export const OrderStatus = { open: "open", paid: "paid" } as const;
export type OrderStatus = (typeof OrderStatus)[keyof typeof OrderStatus];

export const Currency = { eur: "EUR", usd: "USD" } as const;
export type Currency = (typeof Currency)[keyof typeof Currency];
