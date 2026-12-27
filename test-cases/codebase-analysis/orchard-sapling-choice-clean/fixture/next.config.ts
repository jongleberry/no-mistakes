const pick = (options = { next: { compress: true } }) => options.next;
export default process.env.LIVE ? pick() : {};
