import type { blue } from './colors'
export async function sample(): Promise<ReturnType<typeof blue>> {
  const { blue: read } = await import('./colors')
  return read()
}
