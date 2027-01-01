import type { Code, Fault, State } from '../ipc/types'

const MESSAGES: Record<Code, string> = {
  denied: 'That action is not allowed.',
  invalid: 'That input is not valid.',
  stale: 'State changed. Refreshing…',
  busy: 'Still working on the last request. Try again.',
  closing: 'The overlay is closing.',
  disconnected: 'Not sent. Chat is disconnected.',
  unavailable: 'This action is currently unavailable.',
  storage: 'Could not save changes. Check permissions and retry.',
  cancelled: 'Action cancelled.',
  conflict: 'That key is already in use.',
  warning: 'That key can also trigger a game action.',
  native: 'The system refused the request.',
  offline: 'Not sent. This channel needs a connection.',
  tooLong: 'Not sent. The message is too long.',
  wrongTarget: 'Not sent. The destination changed. Check it and send again.',
  unwritten: 'Not sent',
  uncertain: 'Delivery unconfirmed. Check chat before sending again.',
  usage: 'Not sent. Check the command. /help lists them.',
  noReplyPeer: 'Not sent. No one has whispered to you yet.',
  noBridge: 'Not sent. No live data from the game. Check that bridge mode is on.',
  noGameRoute: 'Not sent. No other player found.',
  gameNotRunning: 'Not sent. Start Fallout 76 first.',
  notQueueable: 'Not sent. Only plain Global, Trade and Event messages wait for a connection.',
  unconfigured: 'Dev backend not configured.',
  slowSignIn: 'Sign-in is taking longer than usual.',
  rateLimited: 'The relay is limiting connections. Trying again later.',
  transport: 'Could not reach the relay.',
  certificate: 'The relay certificate is not valid.',
  protocol: 'The relay sent an unexpected reply.',
  readOnly: 'File is read-only. Check file permissions and retry.',
  corrupt: 'Saved settings were corrupted and reset to defaults.',
  incompatible: 'Saved settings use a newer format and cannot be overwritten.',
  focusDenied: 'Could not take keyboard focus. Click the overlay.',
  inputGrab: 'The game holds the mouse. Use borderless windowed mode.',
  renewed: 'Sign-in renewed.',
  sentCommand: 'Sent command to server',
  deliveryUnconfirmed: 'Delivery unconfirmed. Check chat before sending again.',
  missedMessages: 'Reconnected. Some messages may be missing.',
  signInFailed: 'Sign-in failed. Try again.',
}

const WITHOUT_NOTICE: readonly Code[] = ['stale', 'closing', 'cancelled']

export const codeMessage = (code: Code): string | undefined => MESSAGES[code]

export function messageOf(code: Code, verb: string | null = null) {
  if (WITHOUT_NOTICE.includes(code)) return null
  const text = MESSAGES[code]
  return verb ? `${text.replace(/\.$/, '')}: ${verb}` : text
}

export const faultMessage = (fault: unknown) =>
  messageOf((fault as Partial<Fault> | null)?.code ?? 'native') ?? null

const PHASES: Record<State['session']['phase'], string> = {
  stopped: 'Not connected.',
  connecting: 'Connecting…',
  authenticating: 'Signing in…',
  connected: 'Connected.',
  backoff: 'Reconnecting…',
  reauthenticationRequired: 'Sign in again.',
  unconfigured: 'Dev backend not configured.',
}

/** The ID stands in until the name is known. */
export const playerOf = ({ name, selected }: State['account']) => name ?? selected?.id ?? ''

export function sessionText({ session, account }: Pick<State, 'session' | 'account'>): string {
  const problem = session.problem && messageOf(session.problem)
  if (problem) return problem
  const player = playerOf(account)
  if (player && session.phase === 'authenticating') return `Signing in as ${player}…`
  if (player && session.phase === 'connected') return `Connected as ${player}.`
  return PHASES[session.phase]
}

const ACCOUNT: Record<Exclude<State['account']['status'], 'ready'>, string> = {
  none: 'Sign in to chat.',
  signingIn: 'Finish signing in in your browser.',
  registering: 'Finish linking your Text Chat account.',
  unreadable: 'Can’t read the Text Chat file. Check the game folder and permissions, then retry.',
  expired: 'Sign-in expired. Sign in again.',
  invalid: 'Sign-in rejected. Sign in again.',
  unregistered: 'The chat service does not know this account. Register it with the Text Chat mod in the game first.',
  nameNeeded: 'Enter your in-game name to connect.',
  signedOut: 'Signed out of the overlay. Sign in to reconnect.',
}

/** Only the Text Chat mod in the game can link the account. */
export const needsRegistration = ({ status, canSignIn }: Pick<State['account'], 'status' | 'canSignIn'>) =>
  !canSignIn && ['none', 'expired', 'invalid', 'unregistered'].includes(status)

export function accountText({ status, canSignIn }: Pick<State['account'], 'status' | 'canSignIn'>): string | null {
  if (!canSignIn && status === 'none') return 'Link your Fallout 76 account to start chatting.'
  if (!canSignIn && status === 'signedOut') return 'Signed out of the overlay.'
  return status === 'ready' ? null : ACCOUNT[status]
}
