const Status = { open: "open", paid: "paid" } as const;
type Status = (typeof Status)[keyof typeof Status];

export { Status };
