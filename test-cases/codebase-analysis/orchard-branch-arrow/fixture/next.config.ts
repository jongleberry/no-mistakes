const canopy = () => { return { basePath: '/docs' }; };
export default process.env.CANOPY ? canopy : {};
