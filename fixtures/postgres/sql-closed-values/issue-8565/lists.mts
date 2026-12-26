export const names = ['cats','dogs'] as const

export function displayName(position: number) {
  const name = names[position]
  if (name) display(name)
}
