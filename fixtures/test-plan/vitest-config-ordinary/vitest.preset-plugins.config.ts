import icons from "@acme/vite-plugin-icons";
import { getViteConfig } from "@acme/site/config";

export default getViteConfig({ plugins: [icons()] });
