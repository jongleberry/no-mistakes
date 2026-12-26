const Merged = { open: "open" } as const;
type Merged = (typeof Merged)[keyof typeof Merged];

export { Merged };

export const Inline = { open: "open" } as const;
export type Inline = (typeof Inline)[keyof typeof Inline];
