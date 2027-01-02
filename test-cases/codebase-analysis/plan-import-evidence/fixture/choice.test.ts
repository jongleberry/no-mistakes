await import(process.env.FAST ? './leaf' : './slow')
await import('./leaf')
