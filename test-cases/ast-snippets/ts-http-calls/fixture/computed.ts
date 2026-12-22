declare const key: string
fetch('/api/items', { ['method']: 'POST' })
fetch('/api/unknown', { [key]: 'POST' })
fetch('/api/override', { method: 'DELETE', [key]: 'POST' })
fetch('/api/known', { [key]: 'POST', method: 'PUT' })
fetch('/api/default', { ['mode']: 'cors' })
