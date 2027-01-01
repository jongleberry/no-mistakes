import * as api from './b'
function check(vi: any) {
  vi.spyOn(api, 'skip')
}
check(custom)
