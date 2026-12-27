import { withPollen } from "pollen-tools";
const canopy = process.env.CANOPY && withPollen(Object.assign({}, { basePath: '/docs' }));
export default canopy || {};
