export const Currency = { eur: "EUR" } as const;
export type Currency = (typeof Currency)[keyof typeof Currency];
