import type { ReactNode } from 'react'

export default function FeedLayout({
  children,
  modal,
  sidebar,
}: {
  children: ReactNode
  modal: ReactNode
  sidebar: ReactNode
}) {
  return <main>{children}{modal}{sidebar}</main>
}
