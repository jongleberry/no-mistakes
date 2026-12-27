const options = { chosen: { next: { basePath: "/docs" } }, other: {} };
const pick = options => options.next;
export default pick(options.chosen);
