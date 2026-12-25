// Unanalyzable: the first glob in main.ts may use it.
export default { path: "/orders" };

// Reported: that glob uses only the default export.
export const title = "Orders";
