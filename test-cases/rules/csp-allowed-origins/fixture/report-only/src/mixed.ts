export const headers = {
  "Content-Security-Policy-Report-Only": "img-src https://next.example.com",
  "Content-Security-Policy": "default-src 'self'; img-src https://cdn.example.com",
};

export const nested = {
  "Content-Security-Policy-Report-Only": "img-src https://next.example.com",
  strict: { "Content-Security-Policy": "img-src https://cdn.example.com https://strict.example.com" },
};
