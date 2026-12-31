export const GET = () => new Response("sunny");
export const fallback = () => new Response("other");
export const prerender = true;
export const config = {};
export const entries = () => [{ id: "a" }];
export const trailingSlash = "never";
export const load = () => ({ ready: true });
