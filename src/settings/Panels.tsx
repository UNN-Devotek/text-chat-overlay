import { useProjection } from '../ipc/store'
import { AccountPanel } from './AccountPanel'
import { SettingsPanel } from './SettingsPanel'
import { SetupPanel } from './SetupPanel'
import './panels.css'

export function Panels() {
  const panel = useProjection(({ state }) => state.window.panel)

  switch (panel) {
    case 'none':
      return null
    case 'setup':
      return <SetupPanel />
    case 'account':
      return <AccountPanel />
    case 'settings':
      return <SettingsPanel />
  }
}
