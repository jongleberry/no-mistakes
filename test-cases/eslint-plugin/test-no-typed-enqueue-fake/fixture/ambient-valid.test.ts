import { queue } from "./queue";

declare const enqueueDeclared: (id: string) => void;
declare const deps: { enqueueTask(id: string): void };
function enqueueLocal(id: string): void {}
const enqueueConst = (id: string): void => {};
class Jobs {
  static enqueueTask(id: string): void {}
  fake() {
    return vi.fn<typeof this.enqueueTask>();
  }
}

export const declared = vi.fn<typeof enqueueDeclared>();
export const declaredMember = vi.fn<typeof deps.enqueueTask>();
export const localFunction = vi.fn<typeof enqueueLocal>();
export const localConst = vi.fn<typeof enqueueConst>();
export const localClass = vi.fn<typeof Jobs.enqueueTask>();
export const unrelatedImport = vi.fn<typeof queue.enqueueTask>();

export function fromParameter(enqueueTask: (id: string) => void, client: typeof deps) {
  return [vi.fn<typeof enqueueTask>(), jest.fn<typeof client.enqueueTask>()];
}

export let signatureParameter: (enqueueTask: () => void) => Mock<typeof enqueueTask>;

export const otherName = vi.fn<typeof sendTask>();
export const otherMember = vi.fn<typeof broker.sendTask>();
export const ownerMatches = vi.fn<typeof enqueueTask.calls>();
export const tuple = vi.fn<(id: string) => void>();
export const otherReceiver = factory.fn<typeof enqueueTask>();

export function shadowedTypes() {
  type Mock<T> = { value: T };
  type Parameters<T> = [T];
  const value: Mock<typeof enqueueTask> | null = null;
  return [value, vi.fn<Parameters<typeof enqueueTask>>()];
}

enqueueSpy.mockClear();
vi.mocked(enqueueTask).mockClear();

import aliased = Space.jobs;
export const importAlias = vi.fn<typeof aliased.enqueueTask>();
export const unionType = vi.fn<typeof enqueueTask | null>();
export const otherUtility = vi.fn<ReturnType<typeof enqueueTask>>();
