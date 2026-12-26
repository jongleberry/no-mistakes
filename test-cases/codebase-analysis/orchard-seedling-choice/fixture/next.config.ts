const pick = (options) => options.next;
export default process.env.LIVE ? pick({ next: { basePath: "/docs" } }) : {};
