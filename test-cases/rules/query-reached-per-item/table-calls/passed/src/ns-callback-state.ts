import { load, trim } from "./load";

export const settings = { load, trim, retries: 1, http: { retries: 1 } };
export const cleanTable: Record<string, typeof trim> = { trim };
