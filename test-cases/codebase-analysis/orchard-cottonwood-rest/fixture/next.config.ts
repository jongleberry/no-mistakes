const options = { chosen: { next: { basePath: "/docs" } }, other: {} };
const pick = (...options) => options[0].next;
export default pick(options.chosen);
