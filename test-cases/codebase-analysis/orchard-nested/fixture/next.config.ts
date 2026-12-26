import { withPollen } from "pollen-tools";
import { withBuds } from "./buds";
const nextConfig = { reactStrictMode: true };
export default withBuds(withPollen(nextConfig, { quiet: true }));
