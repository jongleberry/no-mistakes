const canopy = () => { return process.env.LOOP ? canopy() : { basePath: '/docs' }; };
export default process.env.CANOPY ? canopy : {};
