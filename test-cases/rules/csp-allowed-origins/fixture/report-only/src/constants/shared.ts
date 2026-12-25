const policy = "default-src 'self'; img-src https://cdn.example.com";

export const headers = [
  { key: "Content-Security-Policy", value: policy },
  { key: "Content-Security-Policy-Report-Only", value: policy },
];
