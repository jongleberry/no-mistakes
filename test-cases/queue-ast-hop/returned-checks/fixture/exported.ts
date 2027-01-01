export const make = ({ queue, name }) => data => queue.add(name, data, {
  deduplication: { id: 'batch', mode: 'debounce', ttl: 5000 },
  removeOnComplete: false,
})
