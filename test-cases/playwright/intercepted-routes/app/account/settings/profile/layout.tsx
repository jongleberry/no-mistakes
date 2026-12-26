import type { ReactNode } from 'react'

export default function ProfileLayout({ children, sheet }: { children: ReactNode, sheet: ReactNode }) {
  return <section>{children}{sheet}</section>
}
