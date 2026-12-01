declare function read(...args: any[]): Promise<any>;
declare const config: { chunkSize: number };
const MAX_CHUNK = 500;
const CHUNK = Math.min(config.chunkSize, MAX_CHUNK);
export async function clampedRuntime(ids: string[], size: number) {
  const chunk = Math.min(size, MAX_CHUNK);
  for (let i = 0; i < ids.length; i += chunk) await read(ids.slice(i, i + chunk));
}
export async function clampedConst(ids: string[]) {
  for (let i = 0; i < ids.length; i += CHUNK) await read(ids.slice(i, i + CHUNK));
}
export async function clampedInline(ids: string[]) {
  for (let i = 0; i < ids.length; i += Math.min(config.chunkSize, MAX_CHUNK)) {
    await read(ids.slice(i, i + Math.min(config.chunkSize, MAX_CHUNK)));
  }
}
export async function clampedInlineLiteralFirst(ids: string[]) {
  for (let i = 0; i < ids.length; i += Math.min(MAX_CHUNK, config.chunkSize)) {
    await read(ids.slice(i, i + Math.min(MAX_CHUNK, config.chunkSize)));
  }
}
export async function controlPerItem(ids: string[]) {
  for (let i = 0; i < ids.length; i++) await read(ids[i]);
}
export async function controlClampedSparse(ids: string[]) {
  for (let i = 0; i < ids.length; i += CHUNK) await read(ids[i]);
}
export async function controlUnclamped(ids: string[], size: number) {
  for (let i = 0; i < ids.length; i += size) await read(ids.slice(i, i + size));
}
export async function controlUnclampedConfig(ids: string[]) {
  for (let i = 0; i < ids.length; i += config.chunkSize) await read(ids.slice(i, i + config.chunkSize));
}
export async function controlClampedToOne(ids: string[]) {
  const chunk = Math.min(config.chunkSize, 1);
  for (let i = 0; i < ids.length; i += chunk) await read(ids.slice(i, i + chunk));
}
export async function controlClampMismatch(ids: string[]) {
  for (let i = 0; i < ids.length; i += Math.min(config.chunkSize, MAX_CHUNK)) {
    await read(ids.slice(i, i + Math.min(config.chunkSize, 1)));
  }
}
export async function controlClampOperandMismatch(ids: string[], other: number) {
  for (let i = 0; i < ids.length; i += Math.min(config.chunkSize, MAX_CHUNK)) {
    await read(ids.slice(i, i + Math.min(other, MAX_CHUNK)));
  }
}
export async function controlInlineOperandWritten(ids: string[], size: number) {
  for (let i = 0; i < ids.length; i += Math.min(size, MAX_CHUNK)) {
    size = 1;
    await read(ids.slice(i, i + Math.min(size, MAX_CHUNK)));
  }
}
export async function controlInlineMemberWritten(ids: string[]) {
  for (let i = 0; i < ids.length; i += Math.min(config.chunkSize, MAX_CHUNK)) {
    config.chunkSize = 1;
    await read(ids.slice(i, i + Math.min(config.chunkSize, MAX_CHUNK)));
  }
}
export async function controlMathShadow(ids: string[], Math: { min(a: number, b: number): number }) {
  const chunk = Math.min(config.chunkSize, MAX_CHUNK);
  for (let i = 0; i < ids.length; i += chunk) await read(ids.slice(i, i + chunk));
}
export async function controlClampedLet(ids: string[]) {
  let chunk = Math.min(config.chunkSize, MAX_CHUNK);
  for (let i = 0; i < ids.length; i += chunk) await read(ids.slice(i, i + chunk));
}
export async function controlClampedMax(ids: string[]) {
  const chunk = Math.max(config.chunkSize, MAX_CHUNK);
  for (let i = 0; i < ids.length; i += chunk) await read(ids.slice(i, i + chunk));
}
export async function controlOuter(groups: string[][]) {
  for (const ids of groups) {
    for (let i = 0; i < ids.length; i += CHUNK) await read(ids.slice(i, i + CHUNK));
  }
}
export async function controlClampSpread(ids: string[], sizes: number[]) {
  const chunk = Math.min(...sizes, MAX_CHUNK);
  for (let i = 0; i < ids.length; i += chunk) await read(ids.slice(i, i + chunk));
}
export async function controlClampCallOperand(ids: string[], size: () => number) {
  for (let i = 0; i < ids.length; i += Math.min(size(), MAX_CHUNK)) {
    await read(ids.slice(i, i + Math.min(size(), MAX_CHUNK)));
  }
}
export async function controlClampSingleArgument(ids: string[]) {
  const chunk = Math.min(config.chunkSize);
  for (let i = 0; i < ids.length; i += chunk) await read(ids.slice(i, i + chunk));
}
export async function controlClampLiteralEnd(ids: string[]) {
  for (let i = 0; i < ids.length; i += Math.min(config.chunkSize, MAX_CHUNK)) {
    await read(ids.slice(i, i + MAX_CHUNK));
  }
}
declare function shrink(target: { chunkSize: number }): void;
export async function controlClampOperandEscaped(ids: string[]) {
  for (let i = 0; i < ids.length; i += Math.min(config.chunkSize, MAX_CHUNK)) {
    shrink(config);
    await read(ids.slice(i, i + Math.min(config.chunkSize, MAX_CHUNK)));
  }
}
export async function controlClampConstantShadowed(ids: string[]) {
  for (let i = 0; i < ids.length; i += Math.min(config.chunkSize, MAX_CHUNK)) {
    const MAX_CHUNK = 1;
    await read(ids.slice(i, i + Math.min(config.chunkSize, MAX_CHUNK)));
  }
}
export async function controlClampInfinityNamedOperand(ids: string[], inf: number) {
  for (let i = 0; i < ids.length; i += Math.min(inf, MAX_CHUNK)) {
    inf = 1;
    await read(ids.slice(i, i + Math.min(inf, MAX_CHUNK)));
  }
}
export async function controlClampSequenceCallee(ids: string[], size: number) {
  for (let i = 0; i < ids.length; i += (size = 1, Math.min)(size, MAX_CHUNK)) {
    await read(ids.slice(i, i + (size = 1, Math.min)(size, MAX_CHUNK)));
  }
}
export async function controlClampSequenceOperand(ids: string[], size: number) {
  for (let i = 0; i < ids.length; i += Math.min((size = 1, size), MAX_CHUNK)) {
    await read(ids.slice(i, i + Math.min(size, MAX_CHUNK)));
  }
}
