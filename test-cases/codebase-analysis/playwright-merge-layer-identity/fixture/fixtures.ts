import { mergeTests, test as base } from '@playwright/test'

export const parentPhoto = base.extend({ baseURL: 'https://example.org/photo/' })
export const childCart = parentPhoto.extend({ baseURL: 'https://example.org/cart/' })
export const childBeforeParent = mergeTests(childCart, parentPhoto)
export const parentBeforeChild = mergeTests(parentPhoto, childCart)
const mergedParentBeforeChild = mergeTests(parentPhoto, childCart)
export const extendedParentBeforeChild = mergedParentBeforeChild.extend({
  baseURL: 'https://example.org/photo/',
})
export const independentPhoto = base.extend({ baseURL: 'https://example.org/photo/' })
export const independentCart = base.extend({ baseURL: 'https://example.org/cart/' })
export const independentPhotoThenCart = mergeTests(independentPhoto, independentCart)
export const independentCartThenPhoto = mergeTests(independentCart, independentPhoto)
const objectPhoto = { baseURL: 'https://example.org/photo/' }
const objectCart = { baseURL: 'https://example.org/cart/' }
export const objectParentPhoto = base.extend(objectPhoto)
export const objectChildCart = objectParentPhoto.extend(objectCart)
export const objectChildBeforeParent = mergeTests(objectChildCart, objectParentPhoto)
