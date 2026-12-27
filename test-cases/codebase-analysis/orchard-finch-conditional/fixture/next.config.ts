const config = { basePath: '/docs' };
const pick = config => config.next;
export default pick({ next: process.env.LIVE ? config : {} });
