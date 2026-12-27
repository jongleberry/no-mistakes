const missing = { next: {} };
const alias = (missing);
const pick = (options = { next: { basePath: "/docs" } }) => options.next;
export default pick(alias);
