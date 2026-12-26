import { useState, type ReactNode } from 'react'
import { useMobile } from '../lib/media'
import { Modal } from './Modal'

type Props = {
  /** Título da folha. */
  title: string
  /** O que está escolhido agora: o texto do botão no celular. */
  current: ReactNode
  /** Linha menor embaixo (ex.: quanto já foi mestrado). */
  detail?: ReactNode
  /** De 0 a 1: a barra do botão. */
  progress?: number
  /** A coluna lateral (`aside.side`). */
  children: ReactNode
}

/**
 * Coluna lateral das páginas com lista (Arsenal, Planetas, Regiões). No computador fica do lado;
 * no celular ela empurraria os itens para longe, então vira um botão que abre a lista numa folha.
 * Escolher uma linha (`.group`) fecha a folha.
 */
export function SidePicker({ title, current, detail, progress, children }: Props) {
  const mobile = useMobile()
  const [open, setOpen] = useState(false)
  if (!mobile) return <>{children}</>
  return (
    <>
      <button className="side-picker panel" aria-haspopup="dialog" onClick={() => setOpen(true)}>
        <span className="side-picker-text">
          <b>{current}</b>
          {detail && <small>{detail}</small>}
        </span>
        <svg width="14" height="14" viewBox="0 0 10 10" fill="none" stroke="currentColor" strokeWidth="1.4" aria-hidden="true">
          <path d="M1.5 3.5 5 7l3.5-3.5" />
        </svg>
        {progress !== undefined && (
          <span className="bar" aria-hidden="true">
            <i style={{ width: `${Math.min(1, Math.max(0, progress)) * 100}%` }} />
          </span>
        )}
      </button>
      {open && (
        <Modal title={title} variant="sheet" onClose={() => setOpen(false)}>
          <div
            className="side-sheet"
            onClick={(e) => {
              if ((e.target as Element).closest('.group')) setOpen(false)
            }}
          >
            {children}
          </div>
        </Modal>
      )}
    </>
  )
}
