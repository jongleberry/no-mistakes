const name = './cli.mts';
import.meta.resolve(name);
const orchard = { resolve: (name: string) => name };
orchard.resolve('./cli.mts');
