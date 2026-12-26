import { useEffect, useRef } from 'react'

type Entry = { id: string; pushed: boolean; close: () => void }

/** Painéis abertos, o de cima por último. */
const stack: Entry[] = []
/** Voltas que a própria página pediu (ao fechar pelo X ou Esc), e que não fecham nada. */
let skip = 0
let listening = false

const current = () => (history.state as { overlay?: string } | null)?.overlay

function onPop() {
  if (skip > 0) {
    skip--
    return
  }
  // fecha de cima para baixo tudo que ficou à frente da entrada atual do histórico
  const here = current()
  while (stack.length) {
    const top = stack[stack.length - 1]
    if (!top.pushed || top.id === here) break
    stack.pop()
    top.close()
  }
}

/**
 * O botão voltar (no Android, o gesto de voltar) fecha o painel ou a folha aberta, como num app,
 * em vez de sair da página. Abrir põe uma entrada no histórico, com o mesmo endereço; fechar de
 * outro jeito (X, Esc) a tira de novo.
 */
export function useBackToClose(onClose: () => void, active = true) {
  const close = useRef(onClose)
  close.current = onClose
  useEffect(() => {
    if (!active) return
    if (!listening) {
      window.addEventListener('popstate', onPop)
      listening = true
    }
    const entry: Entry = { id: Math.random().toString(36).slice(2), pushed: false, close: () => close.current() }
    stack.push(entry)
    // depois de montar: um painel que abre e fecha na hora (o StrictMode faz isso) não mexe no histórico
    const timer = setTimeout(() => {
      // o estado do roteador continua junto: para ele, é a mesma página
      history.pushState({ ...(history.state as object | null), overlay: entry.id }, '')
      entry.pushed = true
    }, 0)
    return () => {
      clearTimeout(timer)
      const at = stack.indexOf(entry)
      if (at >= 0) stack.splice(at, 1)
      // ainda na entrada do painel (fechou pelo X ou pelo Esc): volta uma, sem fechar mais nada
      if (entry.pushed && current() === entry.id) {
        skip++
        history.back()
      }
    }
  }, [active])
}
