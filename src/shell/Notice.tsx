import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { createPortal } from 'react-dom'
import { isGlobal } from '../chat/channels'
import { oneLine } from '../chat/text'
import { useProjection, useStore } from '../ipc/store'
import type { AccountOp } from '../ipc/types'
import { useExpiryWarning } from './expiry'
import { chatZoom, visualRect } from './geometry'
import { accountText, messageOf } from './messages'
import { useShell } from './surface'

const TOAST_MS = 3500
const CLICK_THROUGH_MS = 1500

export type Toast = { text: string, duration: number }
type Notify = (text: string, duration?: number) => void

/** One replaceable toast. The newest text wins. */
export function useToast() {
  const [toast, setToast] = useState<Toast | null>(null)
  useEffect(() => {
    if (!toast) return
    const timer = setTimeout(() => setToast(null), toast.duration)
    return () => clearTimeout(timer)
  }, [toast])
  const [notify] = useState((): Notify => (text, duration = TOAST_MS) => setToast({ text, duration }))
  return { toast, notify }
}

export function useActionNotices(notify: (text: string) => void) {
  const store = useStore()
  useEffect(() => store.onAction(action => {
    const text = action.kind === 'notice' && messageOf(action.code, action.verb)
    if (text) notify(text)
  }), [store, notify])
}

/** Alert rows are part of the combined feed. Other views show them as a toast. */
export function useAlertNotices(notify: (text: string) => void) {
  const store = useStore()
  useEffect(() => {
    let last = store.get()?.rows.at(-1)
    return store.watch(() => {
      const projection = store.get()
      if (!projection) return
      const { rows, state: { chat: { view } } } = projection
      const added = last ? rows.slice(rows.lastIndexOf(last) + 1) : rows
      const appended = added.length < rows.length || !last
      last = rows.at(-1)
      const combined = view.kind === 'combined' || isGlobal(view)
      const alert = appended && !combined && added.filter(row => row.channel === 2 && !row.playback).at(-1)
      if (alert) notify(oneLine(alert))
    })
  }, [store, notify])
}

export function useClickThroughNotice(notify: Notify) {
  const store = useStore()
  useEffect(() => {
    const manual = () => store.get()?.state.window.pointer === 'manual'
    let last = manual()
    return store.watch(() => {
      const next = manual()
      if (next !== last) notify(next ? 'Click-through on.' : 'Click-through off.', CLICK_THROUGH_MS)
      last = next
    })
  }, [store, notify])
}

function usePersistent(): { text: string, action?: string, run?: () => Promise<null> } | null {
  const store = useStore()
  const { status, canSignIn, refreshUnsaved } = useProjection(({ state }) => state.account)
  const { phase, problem } = useProjection(({ state }) => state.session)
  const expiry = useExpiryWarning()
  const account = (kind: 'retry' | 'retrySave' | 'cancelSignIn') => () => store.call('account', { kind } satisfies AccountOp)
  if (phase === 'unconfigured') return { text: messageOf('unconfigured')! }
  const text = accountText({ status, canSignIn })
  if (text) {
    if (status === 'signingIn') return { text, action: 'Cancel', run: account('cancelSignIn') }
    if (status === 'unreadable') return { text, action: 'Retry', run: account('retry') }
    return { text, action: canSignIn && status !== 'nameNeeded' ? 'Sign in' : 'Account', run: () => store.call('panel', { kind: 'openAccount' }) }
  }
  if (refreshUnsaved) {
    return {
      text: 'Sign-in renewed for this session only. Check file permissions and retry saving.',
      action: 'Retry', run: account('retrySave'),
    }
  }
  const failure = problem && messageOf(problem)
  if (failure) return { text: failure, action: 'Retry', run: account('retry') }
  return expiry ? { text: expiry } : null
}

/** Popups cover the chat, so the toast is drawn above both. */
function ToastBox({ text }: { text: string }) {
  const place = useRef<HTMLSpanElement>(null)
  const [style, setStyle] = useState({})
  useLayoutEffect(() => {
    const follow = () => {
      const zoom = chatZoom()
      setStyle({ zoom, bottom: (innerHeight - visualRect(place.current!).top) / zoom })
    }
    follow()
    const resize = new ResizeObserver(follow)
    resize.observe(place.current!.parentElement!)
    addEventListener('resize', follow)
    return () => {
      resize.disconnect()
      removeEventListener('resize', follow)
    }
  }, [])
  return <>
    <span ref={place} className="toast-place" />
    {createPortal(<div className="notice notice-toast" role="status" style={style}>{text}</div>, document.body)}
  </>
}

export function Notice({ toast }: { toast: Toast | null }) {
  const { report } = useShell()
  const persistent = usePersistent()
  if (toast) return <ToastBox text={toast.text} />
  if (!persistent) return null
  const { text, action, run } = persistent
  return (
    <div className="notice" role="status">
      <span>{text}</span>
      {run && <button type="button" className="button" onClick={() => run().catch(report)}>{action}</button>}
    </div>
  )
}
