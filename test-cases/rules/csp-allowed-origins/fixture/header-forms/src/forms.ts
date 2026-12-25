type Header = { key: string; value: string };

export function variables(headers: Headers, next: string): Header[] {
  headers.set("Content-Security-Policy-Report-Only", next);
  headers.set("Content-Security-Policy", "default-src 'self'; img-src https://cdn.example.com");
  return [
    { key: "Content-Security-Policy-Report-Only", value: next },
    { key: "Content-Security-Policy", value: "default-src 'self'; img-src https://cdn.example.com" },
  ];
}

export const severalLines: Header[] = [
  {
    key: "Content-Security-Policy-Report-Only",
    value: [
      "default-src 'self'",
      "img-src 'self'",
    ].join("; "),
  },
  {
    key: "Content-Security-Policy",
    value: [
      "default-src 'self'",
      "img-src https://cdn.example.com",
    ].join("; "),
  },
];

export const templates = {
  "Content-Security-Policy-Report-Only": `
    default-src 'self';
    img-src 'self';
  `,
  "Content-Security-Policy": `
    default-src 'self';
    img-src https://cdn.example.com;
  `,
};
