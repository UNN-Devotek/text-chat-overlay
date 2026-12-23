import { useMemo, useRef } from 'react'
import { sameView, useProjection, useStore } from '../ipc/store'
import type { LayoutEdit, Navigation, View } from '../ipc/types'
import { useShell } from '../shell/surface'
import { editable, layoutOf } from './channels'

/** The selected view, as the same object until it really changes. */
export function useView(): View {
  const view = useProjection(({ state }) => state.chat.view)
  const stable = useRef(view)
  if (!sameView(stable.current, view)) stable.current = view
  return stable.current
}

export function useNavigation() {
  const store = useStore()
  const { report } = useShell()
  return useMemo(() => {
    const navigate = (input: Navigation) => void store.call('navigate', input).catch(report)
    return {
      select: (view: View) => navigate({ kind: 'select', view }),
      jump: (key: string) => navigate({ kind: 'jump', key }),
      ignore: (sender: string) => navigate({ kind: 'ignore', sender }),
      recent: (emoji: string) => navigate({ kind: 'recent', emoji }),
      editLayout(change: (layout: LayoutEdit) => LayoutEdit) {
        const value = editable(change(layoutOf(store.get()!.state)))
        void store.call('preferences', { kind: 'edit', change: { kind: 'layout', value } }).catch(report)
      },
      resetLayout: () => void store.call('preferences', { kind: 'resetLayout' }).catch(report),
    }
  }, [store, report])
}
export type Navigate = ReturnType<typeof useNavigation>
