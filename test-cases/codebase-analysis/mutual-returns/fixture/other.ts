import { query } from './query'

function left(x) {
  if (x.done) return query
  if (x.k === 0) return right(x.next)
  if (x.k === 1) return right(x.next)
  if (x.k === 2) return right(x.next)
  if (x.k === 3) return right(x.next)
  if (x.k === 4) return right(x.next)
  if (x.k === 5) return right(x.next)
  if (x.k === 6) return right(x.next)
  if (x.k === 7) return right(x.next)
  return right(x.next).filter(Boolean)
}

function right(x) {
  if (x.k === 0) return left(x.next)
  if (x.k === 1) return left(x.next)
  if (x.k === 2) return left(x.next)
  if (x.k === 3) return left(x.next)
  if (x.k === 4) return left(x.next)
  if (x.k === 5) return left(x.next)
  if (x.k === 6) return left(x.next)
  if (x.k === 7) return left(x.next)
  if (x.done) return query
  return left(x.next).filter(Boolean)
}

query()
left({})()
right({})()
