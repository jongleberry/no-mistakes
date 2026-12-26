'use client'
import { useRouter } from 'next/navigation'

export default function Go() {
  const router = useRouter()
  return <button onClick={() => router.push('/photo/42')}>Open photo</button>
}
