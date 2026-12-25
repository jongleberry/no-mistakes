export default [
  { rules: { "no-var": "error", "max-lines": ["error", { max: 300 }] } },
  { files: ["options/src/warned.js"], rules: { "no-var": "off" } },
];
