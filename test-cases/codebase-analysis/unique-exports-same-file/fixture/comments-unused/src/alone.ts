// no-mistakes-disable-next-line unique-exports
export const Locale = { en: "en" } as const;
// no-mistakes-disable-next-line unique-exports
export type Locale = (typeof Locale)[keyof typeof Locale];
