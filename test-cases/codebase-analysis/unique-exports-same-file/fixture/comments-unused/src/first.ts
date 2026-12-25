// no-mistakes-disable-next-line unique-exports
export const Status = { open: "open" } as const;
// no-mistakes-disable-next-line unique-exports
export type Status = (typeof Status)[keyof typeof Status];
