export const orders = new URL("/v1/orders", "https://api.example.com");
export const cdnLogo = new URL("https://cdn.example.com/logo.svg", import.meta.url);
export const protocolLogo = new URL("//cdn.example.com/logo.svg", import.meta.url);
export const rootLogo = new URL("/logo.svg", import.meta.url);
export const inlineLogo = new URL("data:image/svg+xml,<svg/>", import.meta.url);
export const self = new URL("?worker", import.meta.url);
