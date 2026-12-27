const args = { outer: { options: undefined } };
const pick = (options = { next: { basePath: "/docs" } }) => options.next;
export default pick(args.outer.options);
