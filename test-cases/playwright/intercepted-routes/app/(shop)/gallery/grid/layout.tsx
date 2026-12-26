import type { ReactNode } from 'react'

export default function GridLayout({ children, drawer }: { children: ReactNode, drawer: ReactNode }) {
  return <section>{children}{drawer}</section>
}
