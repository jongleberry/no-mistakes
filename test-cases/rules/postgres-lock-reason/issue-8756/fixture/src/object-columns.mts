const EXPRESSIONS = { id: 'w.id', label: 'upper(w.label) AS label' }

export const FROM_OBJECT = Object.values(EXPRESSIONS).join(', ')
