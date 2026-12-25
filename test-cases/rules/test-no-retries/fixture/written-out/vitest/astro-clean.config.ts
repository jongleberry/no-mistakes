import { getViteConfig } from "astro/config";

export default getViteConfig({ test: { retry: 0 } });
