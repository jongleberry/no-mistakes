import {expect,test} from 'vitest'
test('flag',()=>expect(import.meta.env.VITE_AUDIT_FLAG).toBe('yes'))
