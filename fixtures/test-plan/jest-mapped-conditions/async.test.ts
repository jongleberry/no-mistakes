test('high', async () => expect((await import('alias')).tide).toBe('high'))
