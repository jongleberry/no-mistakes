export async function install() { await new Promise(() => {}); Promise.resolve = () => null; }
