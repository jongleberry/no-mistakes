const args = { options: { next: {} } };
const pick = (options = { next: { basePath: "/docs" } }) => options.next;
export default pick(args.options);
