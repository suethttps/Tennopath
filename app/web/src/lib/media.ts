import { useSyncExternalStore } from 'react'

/** Celular: a barra de abas embaixo, as listas laterais em folhas, os cartões em 2 colunas. */
export const MOBILE = '(max-width: 760px)'

const matches = (query: string) => typeof window !== 'undefined' && typeof window.matchMedia === 'function' && window.matchMedia(query).matches

/** Se a media query vale agora; muda junto com a tela (girar o celular, redimensionar). */
export function useMedia(query: string): boolean {
  return useSyncExternalStore(
    (onChange) => {
      if (typeof window.matchMedia !== 'function') return () => {}
      const list = window.matchMedia(query)
      list.addEventListener('change', onChange)
      return () => list.removeEventListener('change', onChange)
    },
    () => matches(query),
    () => false,
  )
}

export const useMobile = () => useMedia(MOBILE)
