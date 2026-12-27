const args = process.env.MODE ? [{ next: { basePath: "/docs" } }] : [{}];
const pick = options => options.next;
export default pick(...args);
