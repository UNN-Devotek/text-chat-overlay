import { state as sample } from '../../tests/app/ipc/fixtures'
import type { Fake } from '../../tests/app/fake/backend'

/** Open one with `/experiments/preview/?state=<name>`. */
export const scenarios: Record<string, (fake: Fake) => void> = {
  mentions: fake => fake.set('chat', { dots: [3, 5], mentions: ['5', '10'], unread: ['8'] }),
  offline({ set }) {
    set('session', { phase: 'backoff', problem: 'transport' })
    set('chat', { queued: 3 })
  },
  signingIn: ({ set }) => set('account', { status: 'signingIn' }),
  signedOut({ set }) {
    set('session', { phase: 'stopped' })
    set('account', { status: 'signedOut', selected: null })
    set('preferences', { layout: null })
  },
  expired({ set }) {
    set('session', { phase: 'reauthenticationRequired' })
    set('account', { status: 'expired' })
  },
  unreadable: ({ set }) => set('account', { status: 'unreadable' }),
  unsaved: ({ set }) => set('account', { refreshUnsaved: true }),
  expiring({ set }) {
    const choices = sample.account.choices.map(choice => ({ ...choice, expiryMs: String(Date.now() + 120_000) }))
    set('account', { choices })
  },
  unconfigured: ({ set }) => set('session', { phase: 'unconfigured' }),
  noBridge({ set }) {
    set('bridge', { status: 'waiting', names: [], count: 0, sendable: [] })
    set('chat', { revealed: [0, 4, 7], view: { kind: 'channel', id: 7 } })
  },
  gameClosed({ set }) {
    set('window', { running: false })
    set('chat', { revealed: [0, 4, 7], view: { kind: 'channel', id: 4 } })
  },
  inbox: ({ set }) => set('chat', { view: { kind: 'inbox' }, unread: ['8'] }),
  whisper: ({ set }) => set('chat', { view: { kind: 'whisper', peer: 'Player B' } }),
  clan: ({ set }) => set('chat', { view: { kind: 'channel', id: 5 } }),
  combined: ({ set }) => set('chat', { view: { kind: 'combined' } }),
  timestamps: ({ set }) =>
    set('preferences', { appearance: { ...sample.preferences.appearance, showTimestamps: true } }),
  idle: ({ set }) => set('preferences', { fadeWhenIdle: true, idleCollapseSeconds: 5 }),
  idleFull: ({ set }) => set('preferences', { fadeWhenIdle: true, idleCollapseSeconds: 5, autoHideMode: 'full' }),
  notice: ({ act }) => act({ kind: 'notice', code: 'deliveryUnconfirmed', verb: null }),
}
