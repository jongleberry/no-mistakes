const canopy = { basePath: '/docs' };
canopy.basePath = process.env.MOUNT ?? '/docs';
export { canopy as default };
