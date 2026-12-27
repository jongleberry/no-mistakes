const args = [1, { next: {} }];
const pick = (options = { next: { basePath: "/docs" } }) => options.next;
export default pick(args[1]);
