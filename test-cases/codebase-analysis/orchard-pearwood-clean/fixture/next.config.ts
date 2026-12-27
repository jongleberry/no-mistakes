const args = { options: {} };
const pick = (options = { next: { basePath: "/docs" } }) => options.next;
export default pick(process.env.LIVE ? args.options : {});
