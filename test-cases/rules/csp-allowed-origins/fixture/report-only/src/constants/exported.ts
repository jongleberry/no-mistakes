export const reportOnly = "default-src 'self'; img-src https://next.example.com";

export const headers = [
  { key: "Content-Security-Policy", value: "default-src 'self'; img-src https://cdn.example.com" },
  { key: "Content-Security-Policy-Report-Only", value: reportOnly },
];
