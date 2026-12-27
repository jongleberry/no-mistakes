const args = { options: undefined };
args.options = { next: { basePath: "/docs" } };
const pick = (options = {}) => options.next;
export default pick(args.options);
