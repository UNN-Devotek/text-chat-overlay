import { StartupProbes } from '../ipc/Probes'
import { useEffect, useMemo, useState } from 'react'
import { Chat } from '../chat/Chat'
import { useProjection, useStore } from '../ipc/store'
import { Panels } from '../settings/Panels'
import { useAppearance } from '../styles/useAppearance'
import { isEditable } from './geometry'
import { Hints } from './Hints'
import { faultMessage } from './messages'
import { Notice, useActionNotices, useAlertNotices, useClickThroughNotice, useToast } from './Notice'
import { ResizeHandles } from './ResizeHandles'
import { ShellContext, createSurface, type Shell } from './surface'
import { TextMenu, textAt } from './TextMenu'
import { useCollapse } from './useCollapse'
import { useComposerFocus } from './useComposerFocus'
import { useIdle } from './useIdle'

function useEscape() {
  const store = useStore()
  useEffect(() => {
    const escape = (event: KeyboardEvent) => {
      if (event.key !== 'Escape' || event.defaultPrevented) return
      if (event.ctrlKey || event.metaKey || event.altKey || event.shiftKey) return
      const { activeElement } = document
      // An open panel closes itself after it has saved pending changes, unless the player is in the chat.
      if (store.get()!.state.window.panel !== 'none' && !activeElement?.closest('#chat-root')) return
      if (activeElement instanceof HTMLElement) activeElement.blur()
      void store.call('surface', { kind: 'returnFocus' }).catch(() => null)
    }
    addEventListener('keydown', escape)
    return () => removeEventListener('keydown', escape)
  }, [store])
}

/** WebKitGTK binds no keys to the edit history. */
function useHistoryKeys() {
  const platform = useProjection(({ state }) => state.build.platform)
  useEffect(() => {
    if (platform !== 'linux') return
    const keyDown = (event: KeyboardEvent) => {
      if (event.defaultPrevented || !event.ctrlKey || event.altKey || event.metaKey) return
      const key = event.key.toLowerCase()
      if (!['y', 'z'].includes(key) || !isEditable(document.activeElement)) return
      event.preventDefault()
      document.execCommand(key === 'y' || event.shiftKey ? 'redo' : 'undo')
    }
    addEventListener('keydown', keyDown)
    return () => removeEventListener('keydown', keyDown)
  }, [platform])
}

/** The browser has one edit history for all fields of the page. */
const keepOtherFields = (event: InputEvent) => {
  if (event.inputType.startsWith('history') && event.target !== document.activeElement) event.preventDefault()
}

export function App() {
  const store = useStore()
  const { toast, notify } = useToast()
  const [surface] = useState(() => createSurface(store))
  const [menu, setMenu] = useState<ReturnType<typeof textAt>>(null)
  const hasPanel = useProjection(({ state }) => state.window.panel !== 'none')
  const generation = useProjection(projection => projection.generation)
  const shell = useMemo<Shell>(() => ({
    surface, notify,
    report(fault) {
      const text = faultMessage(fault)
      if (text) notify(text)
    },
  }), [surface, notify])

  useAppearance()
  useActionNotices(notify)
  useAlertNotices(notify)
  useClickThroughNotice(notify)
  useComposerFocus()
  useEscape()
  useHistoryKeys()
  const collapse = useCollapse(surface)
  useIdle(surface, collapse)
  useEffect(() => surface.observe(), [surface])
  useEffect(() => store.onAction(({ kind }) => { if (kind === 'remeasure') surface.resend() }), [store, surface])
  useEffect(() => {
    // Fields keep the menu of the system. Rows and lists open their own.
    const openMenu = (event: MouseEvent) => {
      if (event.defaultPrevented || isEditable(event.target as Element)) return
      event.preventDefault()
      setMenu(textAt(event))
    }
    document.addEventListener('contextmenu', openMenu)
    document.addEventListener('beforeinput', keepOtherFields)
    return () => {
      document.removeEventListener('contextmenu', openMenu)
      document.removeEventListener('beforeinput', keepOtherFields)
    }
  }, [])

  return (
    <ShellContext value={shell}>
      {import.meta.env.MODE === 'perf-probes' && <StartupProbes />}
      <main id="chat-root" data-chat-root="" data-panel={hasPanel || undefined}>
        <Chat key={generation} notice={<Notice toast={toast} />} hints={<Hints />} />
      </main>
      <Panels />
      <ResizeHandles />
      {menu && <TextMenu target={menu} onClose={() => setMenu(null)} />}
    </ShellContext>
  )
}
