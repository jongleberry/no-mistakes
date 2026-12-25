const cspHeader = `
  default-src 'self';
  img-src https://cdn.example.com;
`;
const cspReportOnlyHeader = `
  default-src 'self';
  img-src https://next.example.com;
`;

module.exports = {
  async headers() {
    return [
      {
        source: "/(.*)",
        headers: [
          { key: "X-Docs", value: "next" },
          { key: "Content-Security-Policy-Report-Only", value: cspReportOnlyHeader.replace(/\n/g, "") },
        ],
      },
    ];
  },
  cspHeader,
};
