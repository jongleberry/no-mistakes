// Unanalyzable: the first glob in main.ts may load it.
export const title = "Orders";

// Reported: a glob loads values, so this type has no production user.
export type OrderRow = { id: string };
