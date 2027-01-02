export * from './input.mts';
export * as ns from './input.mts';
export type { InputType } from './input.mts';
export { type InputType as RenamedType } from './input.mts';
export type LocalAlias = { id: string };
export type { LocalAlias };
export const local = 1;
export { local as localOut };
export {} from './side-effect.mts';
import './side-effect.mts';
// export { fake } from './input.mts';
export const text = "export * from './input.mts'";
export const tpl = `
export { fake } from './input.mts';
`;
export interface LocalInterface {
  id: string;
}
