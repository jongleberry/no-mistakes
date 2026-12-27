const args = [{}];
args[0] = { next: { basePath: "/docs" } };
const pick = options => options.next;
export default pick(...[...args]);
