import { useEffect, useId, useRef, type KeyboardEvent, type ReactNode } from 'react'
import { createPortal } from 'react-dom'
import { useBackToClose } from '../lib/backClose'
import { t } from '../lib/i18n'

type Props = {
  title: string
  alert?: boolean
  /** `sheet`: folha que sobe de baixo, com um X (as listas e o menu "Mais" no celular). `wide`: larga, também com o X. */
  variant?: 'dialog' | 'sheet' | 'wide'
  onClose: () => void
  children: ReactNode
}

/**
 * Janela sobre a página. O foco começa no controle com `data-autofocus` e não sai dela; Esc ou um
 * clique fora fecham. Fica no `body`: dentro de um `.panel`, o recorte a cortaria.
 */
export function Modal({ title, alert = false, variant = 'dialog', onClose, children }: Props) {
  const id = useId()
  const box = useRef<HTMLDivElement>(null)
  // as folhas fazem as vezes de uma tela: o voltar as fecha
  useBackToClose(onClose, variant === 'sheet')

  useEffect(() => {
    const before = document.activeElement
    // sem um controle marcado, a própria janela: o Tab e o Esc precisam do foco dentro dela
    const first = box.current?.querySelector<HTMLElement>('[data-autofocus]') ?? box.current
    first?.focus()
    // devolve o foco ao botão que abriu
    return () => {
      if (before instanceof HTMLElement) before.focus()
    }
  }, [])

  const onKeyDown = (e: KeyboardEvent) => {
    // events bubble through the portal: whatever opened the dialog must not react to them
    e.stopPropagation()
    if (e.key === 'Escape') {
      onClose()
    } else if (e.key === 'Tab') {
      e.preventDefault()
      const controls = [...(box.current?.querySelectorAll<HTMLElement>('button:enabled, input:enabled:not([hidden]), textarea, a[href]') ?? [])]
      const at = controls.indexOf(document.activeElement as HTMLElement)
      const next = e.shiftKey ? (at <= 0 ? controls.length - 1 : at - 1) : (at + 1) % controls.length
      controls[next]?.focus()
    }
  }

  return createPortal(
    <div className={`modal-backdrop${variant === 'dialog' ? '' : ` ${variant}-backdrop`}`} onClick={(e) => {
        e.stopPropagation()
        if (e.target === e.currentTarget) onClose()
      }} onKeyDown={onKeyDown}>
      <div
        ref={box}
        className={`modal panel${variant === 'dialog' ? '' : ` ${variant}`}`}
        tabIndex={-1}
        role={alert ? 'alertdialog' : 'dialog'}
        aria-modal="true"
        aria-labelledby={`${id}-title`}
        aria-describedby={`${id}-body`}
      >
        {variant !== 'dialog' ? (
          // título e X presos no topo enquanto a lista rola
          <div className="sheet-head">
            <h2 id={`${id}-title`}>{title}</h2>
            <button className="sheet-close" onClick={onClose} aria-label={t('Fechar', 'Close')}>
              ×
            </button>
          </div>
        ) : (
          <h2 id={`${id}-title`}>{title}</h2>
        )}
        <div id={`${id}-body`}>{children}</div>
      </div>
    </div>,
    document.body,
  )
}
