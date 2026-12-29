import { value } from "./none";

declare const alpha: { register(entry: number): void };
declare const beta: typeof alpha;

alpha.register(value);
alpha.register(value);
beta.register(value);
beta.register(value);
beta.register(value);
