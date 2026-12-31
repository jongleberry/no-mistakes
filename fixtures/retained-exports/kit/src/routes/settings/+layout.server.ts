export const load = () => ({ ready: true });
export const prerender = true;
export const ssr = true;
export const csr = false;
export const trailingSlash = "never";
export const config = {};
export const entries = () => [{ id: "a" }];
export const actions = { default: async () => ({ saved: true }) };
