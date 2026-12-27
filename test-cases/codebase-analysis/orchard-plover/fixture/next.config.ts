const args = [];
args.push({ next: { basePath: '/docs' } });
const pick = options => options.next;
export default pick(...args);
