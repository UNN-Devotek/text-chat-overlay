import { useProjection } from '../ipc/store'
import type { BindingTarget } from '../ipc/types'
import catalog from '../shared/commands.json'
import { CloseButton, Popup } from '../shell/Popup'
import { relayCommands } from './relayCommands'

const ACTIONS: Partial<Record<BindingTarget, string>> = {
  focus: 'Chat', toggle: 'Show or hide', settings: 'Settings', nextChannel: 'Next channel', prevChannel: 'Previous channel',
  clanChat: 'Clan chat', goGlobal: 'Global chat', clickThrough: 'Click-through',
}

export function LocalHelp({ topic, onClose }: { topic: 'help' | 'keybinds', onClose: () => void }) {
  const keys = useProjection(({ state }) => state.preferences.keys)
  const moderator = useProjection(({ state }) => state.session.moderator)
  const lines = topic === 'help'
    ? [
      ...catalog.commands.map(({ usage, names, description }) =>
        [usage, names.length > 1 ? `${description} (${names.slice(1).join(', ')})` : description]),
      ...relayCommands(moderator).map(({ usage, description }) => [usage, description]),
      ...Object.entries(catalog.events).map(([name, event]) => [name, `Call ${event}`]),
    ]
    : keys.map(({ action, keybind }) => [
      keybind.replace('CommandOrControl', 'Ctrl') || 'Not set', ACTIONS[action] ?? `Position ${action.replace('preset', '')}`,
    ])
  const title = topic === 'help' ? 'Commands' : 'Key bindings'
  return (
    <Popup at={{ x: innerWidth / 2, y: innerHeight / 2, alignX: 'center', alignY: 'center' }} layer="menu" role="dialog"
      label={title} className="local-help" onClose={onClose}>
      <h2>{title}</h2>
      <p>Only you can see this.</p>
      <dl>{lines.map(([name, text]) => <div key={name + text}><dt>{name}</dt><dd>{text}</dd></div>)}</dl>
      <CloseButton onClick={onClose} />
    </Popup>
  )
}
