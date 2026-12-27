const pick = (options = { next: { basePath: "/docs" } }) => options.next;
export default process.env.LIVE ? pick() : {};
