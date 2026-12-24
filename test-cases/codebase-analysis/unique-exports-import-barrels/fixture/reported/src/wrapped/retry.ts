import { load as loadOnce } from "./load";

const load = async () => (await loadOnce()) || loadOnce();

export { load };
