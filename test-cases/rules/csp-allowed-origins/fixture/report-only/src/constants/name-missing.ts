import { CSP_HEADER } from "@acme/headers";

export const headers = [
  { key: CSP_HEADER, value: "default-src 'self'; img-src https://next.example.com" },
  { key: "Content-Security-Policy", value: "default-src 'self'; img-src https://cdn.example.com" },
];
