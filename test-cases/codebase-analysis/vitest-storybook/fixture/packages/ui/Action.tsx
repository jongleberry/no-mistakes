import React from 'react'
import { Slot } from '@radix-ui/react-slot'
import styles from './action.module.css'
import { label } from './token'

export const Action = React.memo(React.forwardRef<HTMLButtonElement, { asChild?: boolean }>(
  ({ asChild }, ref) => {
    const Tag = asChild ? Slot : 'button'
    return <Tag ref={ref} className={styles.button}>{label}</Tag>
  },
))
