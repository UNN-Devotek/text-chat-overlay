import { useCallback, useEffect } from 'react'
import { useProjection, useStore } from '../ipc/store'
import type { State } from '../ipc/types'
import { chatElement, visualRect } from './geometry'
import type { Surface } from './surface'

const REVEAL_MS = 260
const RESIZE_MS = 60
const SETTLE_MS = 550
const FALLBACK_HEIGHT = 62
const FULL_HEIGHT = 1

export function stripHeight(measured: number): number {
  const plausible = measured >= 24 && measured <= 160
  return Math.ceil(plausible ? measured : FALLBACK_HEIGHT) + 1
}

function measure(): number {
  const chat = chatElement()
  const row = chat && [...chat.querySelectorAll('[data-tab-row]')].at(-1)
  if (!row) return stripHeight(NaN)
  const top = visualRect(chat).top
  const { bottom } = visualRect(row)
  const overhang = [...row.querySelectorAll<HTMLElement>('*')]
    .filter(child => child.offsetParent !== null)
    .map(child => visualRect(child).bottom)
    .filter(edge => edge <= bottom + 8)
  return stripHeight(Math.max(bottom, ...overhang) - top)
}

/** Runs once every matching transition has finished, unless cancelled first. */
export function afterTransition(element: HTMLElement, property: string, finish: () => void) {
  let active = true
  const frame = requestAnimationFrame(async () => {
    const running = element.getAnimations()
      .filter(animation => animation instanceof CSSTransition && animation.transitionProperty === property)
    await Promise.allSettled(running.map(animation => animation.finished))
    if (active) finish()
  })
  return () => {
    active = false
    cancelAnimationFrame(frame)
  }
}

function resetScroll() {
  const elements = [document.scrollingElement, document.body, chatElement()]
  elements.forEach(element => { if (element) element.scrollTop = 0 })
}

/** Hides content before Rust shrinks the window, and reveals it after Rust has grown it again. */
export function useCollapse(surface: Surface) {
  const store = useStore()
  const mode = useProjection(({ state }) => state.window.mode)
  const generation = useProjection(({ state }) => state.window.collapseGeneration)
  const autoHideMode = useProjection(({ state }) => state.preferences.autoHideMode)

  const collapse = useCallback((from: State['window']['mode'] = 'expanded') => {
    if (store.get()?.state.window.mode !== from) return
    const height = autoHideMode === 'full' ? FULL_HEIGHT : measure()
    document.documentElement.style.setProperty('--collapse-height', `${height}px`)
    store.call('surface', { kind: 'collapse', height }).catch(() => null)
  }, [store, autoHideMode])

  useEffect(() => {
    const root = document.documentElement
    const reveal = () => {
      delete root.dataset.collapse
      surface.limit(Infinity)
    }
    if (mode === 'expanded') return reveal()
    if (mode === 'expanding') {
      const timer = setTimeout(reveal, REVEAL_MS)
      return () => clearTimeout(timer)
    }
    const height = autoHideMode === 'full' ? FULL_HEIGHT : measure()
    root.style.setProperty('--collapse-height', `${height}px`)
    root.dataset.collapse = autoHideMode
    if (mode === 'collapsing') {
      return afterTransition(document.body, autoHideMode === 'full' ? 'opacity' : 'clip-path', () => {
        store.call('surface', { kind: 'settled', generation }).catch(() => null)
      })
    }
    surface.limit(height)
    let settled = Date.now()
    let timer: ReturnType<typeof setTimeout>
    const repair = () => {
      clearTimeout(timer)
      timer = setTimeout(() => {
        if (Date.now() - settled < SETTLE_MS) return
        settled = Date.now()
        resetScroll()
        collapse('collapsed')
      }, RESIZE_MS)
    }
    addEventListener('resize', repair)
    return () => {
      clearTimeout(timer)
      removeEventListener('resize', repair)
    }
  }, [store, surface, mode, generation, autoHideMode, collapse])

  // A focus request shows the composer without waiting for the native animation.
  useEffect(() => store.onAction(({ kind }) => {
    if (kind !== 'focus' && kind !== 'wake') return
    delete document.documentElement.dataset.collapse
    surface.limit(Infinity)
  }), [store, surface])

  return collapse
}
