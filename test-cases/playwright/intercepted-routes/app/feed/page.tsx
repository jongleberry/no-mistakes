import Link from 'next/link'

export default function Feed() {
  return (
    <div>
      <Link href="/photo/42">Open photo</Link>
      <Link href="/feed/item/7">Open item</Link>
    </div>
  )
}
