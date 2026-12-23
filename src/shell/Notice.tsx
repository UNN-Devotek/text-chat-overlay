import { useEffect, useState } from 'react'
import { isGlobal } from '../chat/channels'
import { oneLine } from '../chat/text'
import { useProjection, useStore } from '../ipc/store'
import type { AccountOp } from '../ipc/types'
import { accountText, messageOf } from './messages'
import { useShell } from './surface'

const TOAST_MS = 3500
const EXPIRY_WARNING_MS = 5 * 60_000

export type Toast = { text: string }

/** One replaceable toast. The newest text wins. */
export function useToast() {
  const [toast, setToast] = useState<Toast | null>(null)
  useEffect(() => {
    if (!toast) return
    const timer = setTimeout(() => setToast(null), TOAST_MS)
    return () => clearTimeout(timer)
  }, [toast])
  const [notify] = useState(() => (text: string) => setToast({ text }))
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

function useExpiry(): string | null {
  const account = useProjection(({ state }) => state.account)
  const connected = useProjection(({ state }) => state.session.phase === 'connected')
  const { selected, choices } = account
  const expiry = Number(choices.find(({ account: { source, id } }) =>
    source === selected?.source && id === selected.id)?.expiryMs ?? 0)
  const [due, setDue] = useState(0)
  useEffect(() => {
    const wait = expiry - EXPIRY_WARNING_MS - Date.now()
    if (!connected || !expiry || wait > 0x7fffffff) return
    const timer = setTimeout(() => setDue(expiry), Math.max(0, wait))
    return () => clearTimeout(timer)
  }, [connected, expiry])
  if (!connected || !expiry || due !== expiry) return null
  const time = new Date(expiry).toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' })
  return `Your sign-in expires at ${time}. Keep chat connected for automatic renewal.`
}

function usePersistent(): { text: string, action?: string, run?: () => Promise<null> } | null {
  const store = useStore()
  const { status, refreshUnsaved } = useProjection(({ state }) => state.account)
  const unconfigured = useProjection(({ state }) => state.session.phase === 'unconfigured')
  const expiry = useExpiry()
  const account = (kind: 'retry' | 'retrySave' | 'cancelSignIn') => () => store.call('account', { kind } satisfies AccountOp)
  if (unconfigured) return { text: messageOf('unconfigured')! }
  const text = accountText(status)
  if (text) {
    if (status === 'signingIn') return { text, action: 'Cancel', run: account('cancelSignIn') }
    if (status === 'unreadable') return { text, action: 'Retry', run: account('retry') }
    return { text, action: 'Sign in', run: () => store.call('panel', { kind: 'openAccount' }) }
  }
  if (refreshUnsaved) {
    return {
      text: 'Sign-in renewed for this session only. Check file permissions and retry saving.',
      action: 'Retry', run: account('retrySave'),
    }
  }
  return expiry ? { text: expiry } : null
}

export function Notice({ toast }: { toast: Toast | null }) {
  const { report } = useShell()
  const persistent = usePersistent()
  if (toast) return <div className="notice notice-toast" role="status">{toast.text}</div>
  if (!persistent) return null
  const { text, action, run } = persistent
  return (
    <div className="notice" role="status">
      <span>{text}</span>
      {run && <button type="button" className="button" onClick={() => run().catch(report)}>{action}</button>}
    </div>
  )
}
