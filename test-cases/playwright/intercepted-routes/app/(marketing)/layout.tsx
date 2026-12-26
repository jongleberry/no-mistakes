import type { ReactNode } from 'react'

export default function MarketingLayout({ children, promo }: { children: ReactNode, promo: ReactNode }) {
  return <section>{children}{promo}</section>
}
