import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { createPortal } from 'react-dom'
import { ALERT } from '../chat/channels'
import { oneLine } from '../chat/text'
import { useProjection, useStore } from '../ipc/store'
import type { AccountOp } from '../ipc/types'
import { useExpiryWarning } from './expiry'
import { chatZoom, visualRect } from './geometry'
import { releaseKey } from './Hints'
import { accountText, messageOf, needsRegistration } from './messages'
import { useShell } from './surface'

const TOAST_MS = 3500

type Notify = (text: string) => void

/** One replaceable toast. The newest text wins. */
export function useToast() {
  const [toast, setToast] = useState<{ text: string } | null>(null)
  useEffect(() => {
    if (!toast) return
    const timer = setTimeout(() => setToast(null), TOAST_MS)
    return () => clearTimeout(timer)
  }, [toast])
  const [notify] = useState((): Notify => text => setToast({ text }))
  return { toast, notify }
}

export function useActionNotices(notify: (text: string) => void) {
  const store = useStore()
  useEffect(() => store.onAction(action => {
    const text = action.kind === 'notice' && messageOf(action.code, action.verb)
    if (text) notify(text)
  }), [store, notify])
}

/** Alert rows are part of every channel. Whispers show them as a toast. */
export function useAlertNotices(notify: (text: string) => void) {
  const store = useStore()
  useEffect(() => store.watch(update => {
    if (update?.kind !== 'feed') return
    const { kind } = store.get()!.state.chat.view
    if (kind !== 'inbox' && kind !== 'whisper') return
    const alert = update.append.filter(row => row.channel === ALERT && !row.playback).at(-1)
    if (alert) notify(oneLine(alert))
  }), [store, notify])
}

export function useClickThroughNotice(notify: Notify) {
  const store = useStore()
  useEffect(() => {
    const manual = () => store.get()?.state.window.pointer === 'manual'
    let last = manual()
    return store.watch(() => {
      const next = manual()
      const key = releaseKey(store.get()!.state)
      const way = key ? `Press ${key} to turn it off.` : 'Turn it off in the tray menu.'
      if (next !== last) notify(next ? `Click-through on. ${way}` : 'Click-through off.')
      last = next
    })
  }, [store, notify])
}

function usePersistent(): { text: string, action?: string, run?: () => Promise<null>, registrationCode?: string } | null {
  const store = useStore()
  const { status, canSignIn, refreshUnsaved, registrationCode } = useProjection(({ state }) => state.account)
  const { phase, problem } = useProjection(({ state }) => state.session)
  const expiry = useExpiryWarning()
  const account = (kind: 'retry' | 'retrySave' | 'cancelSignIn') => () => store.call('account', { kind } satisfies AccountOp)
  if (status === 'registering' && registrationCode !== null) {
    return {
      text: 'Verification code',
      registrationCode,
      action: 'Open registration page',
      run: () => store.call('open_link', { kind: 'app', target: { kind: 'register' } }),
    }
  }
  if (phase === 'unconfigured') return { text: messageOf('unconfigured')! }
  const text = accountText({ status, canSignIn })
  if (text) {
    if (status === 'signingIn') return { text, action: 'Cancel', run: account('cancelSignIn') }
    if (status === 'signedOut' && !canSignIn) return { text, action: 'Sign in', run: account('retry') }
    if (status === 'unreadable') return { text, action: 'Retry', run: account('retry') }
    const action = needsRegistration({ status, canSignIn }) ? 'Show steps' : canSignIn && status !== 'nameNeeded' ? 'Sign in' : 'Account'
    return { text, action, run: () => store.call('panel', { kind: 'openAccount' }) }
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

export function Notice({ toast }: { toast: { text: string } | null }) {
  const { report } = useShell()
  const persistent = usePersistent()
  if (toast) return <ToastBox text={toast.text} />
  if (!persistent) return null
  const { text, action, run, registrationCode } = persistent
  return (
    <div className="notice" role="status">
      <span>{text}{registrationCode && <> <code className="registration-code">{registrationCode}</code></>}</span>
      {run && <button type="button" className="button" onClick={() => run().catch(report)}>{action}</button>}
    </div>
  )
}
