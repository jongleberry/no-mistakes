const options = { chosen: { next: { basePath: "/docs" } }, other: {} };
const pick = options => options.next;
export default process.env.LIVE ? pick(options.chosen) : {};
