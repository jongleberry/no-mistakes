const pick = (options) => options.next;
export default process.env.LIVE ? pick({ preview: { basePath: "/docs" }, next: {} }) : {};
