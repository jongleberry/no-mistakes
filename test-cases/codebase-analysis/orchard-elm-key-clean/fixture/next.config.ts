const args = { options: undefined };
args.preview = { next: { basePath: "/docs" } };
const pick = (options = {}) => options.next;
export default pick(args.options);
