function fallback(value = Math.random()) {
  return value;
}
function read({ value }: { value: number }) {
  return value;
}
function inline() { return 3; }
function text() {
  return `
    plain
  `;
}
function tail() {
  return `
    plain
  `.trim();
}
export default function example(
  value: number,
) {
  return value;
}
