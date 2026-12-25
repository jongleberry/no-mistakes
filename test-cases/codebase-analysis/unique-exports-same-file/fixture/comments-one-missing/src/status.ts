// no-mistakes-disable-next-line unique-exports
export const Currency = { usd: "USD" } as const;
export type Currency = (typeof Currency)[keyof typeof Currency];
