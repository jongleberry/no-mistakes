const args = [{ next: {} }];
args[1] = { next: { basePath: "/docs" } };
const pick = options => options.next;
export default pick(...args);
