import { getViteConfig } from "astro/config";
import { astroOptions } from "../src/astro";

export default getViteConfig({ test: { retry: 0 } }, astroOptions);
