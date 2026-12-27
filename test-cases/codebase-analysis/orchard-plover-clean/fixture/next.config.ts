const args = [{ next: {} }];
const unrelated = [];
unrelated.push({ next: { basePath: '/docs' } });
const pick = options => options.next;
export default pick(...args);
