import { guardStepA } from './mutual-guard-a.mts';

export async function guardStepB(id: string, _obj: { x: number }): Promise<void> {
  return guardStepA(id);
}
