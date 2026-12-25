export const taxed = async () => (await import("./tax"))["vat"](1);
