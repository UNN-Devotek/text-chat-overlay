import type { Code, Fault, State } from '../ipc/types'

const MESSAGES: Record<Code, string | null> = {
  denied: 'That action is not allowed.',
  invalid: 'That input is not valid.',
  stale: null,
  busy: 'Still working on the last request. Try again.',
  closing: null,
  disconnected: 'Not sent. Chat is disconnected.',
  unavailable: 'That is not available right now.',
  storage: 'Could not save. Check disk space and permissions.',
  cancelled: null,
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
  noBridge: 'Not sent. No live data from the server bridge mod.',
  noGameRoute: 'Not sent. No other player found.',
  noGameChannels: 'Not sent. The chat service does not accept this channel from the overlay yet.',
  gameNotRunning: 'Not sent. Start Fallout 76 first.',
  gameRunning: 'Close Fallout 76 first.',
  notQueueable: 'Not sent. Only plain Global, Trade and Event messages wait for a connection.',
  unconfigured: 'Dev backend not configured.',
  slowSignIn: 'Sign-in is taking longer than usual.',
  rateLimited: 'The relay is limiting connections. Trying again later.',
  transport: 'Could not reach the relay.',
  certificate: 'The relay certificate is not valid.',
  protocol: 'The relay sent an unexpected reply.',
  unsupportedMessage: 'The relay does not support that action.',
  readOnly: 'Could not save. The settings file is read-only.',
  corrupt: 'Saved data was damaged. Defaults are in use.',
  incompatible: 'Saved data comes from a newer version.',
  focusDenied: 'Could not take keyboard focus. Click the overlay.',
  inputGrab: 'The game holds the mouse. Use borderless windowed mode.',
  renewed: 'Sign-in renewed.',
  sentCommand: 'Sent command to server',
  deliveryUnconfirmed: 'Delivery unconfirmed. Check chat before sending again.',
  missedMessages: 'Reconnected. Some messages may be missing.',
  signInFailed: 'Sign-in failed. Try again.',
}

export function messageOf(code: Code, verb: string | null = null) {
  const text = MESSAGES[code]
  return verb && text ? `${text.replace(/\.$/, '')}: ${verb}` : text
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

export function sessionText({ session, account }: Pick<State, 'session' | 'account'>): string {
  const problem = session.problem && messageOf(session.problem)
  if (problem) return problem
  const id = account.selected?.id
  if (id && session.phase === 'authenticating') return `Signing in as ${id}…`
  if (id && session.phase === 'connected') return `Connected as ${id}.`
  return PHASES[session.phase]
}

const ACCOUNT: Record<Exclude<State['account']['status'], 'ready'>, string> = {
  none: 'Sign in to chat.',
  signingIn: 'Finish signing in in your browser.',
  unreadable: 'Can’t read the Text Chat file. Check the game folder and permissions, then retry.',
  expired: 'Sign-in expired. Sign in again.',
  invalid: 'Sign-in rejected. Sign in again.',
  nameNeeded: 'Enter your in-game name to connect.',
  signedOut: 'Signed out of the overlay. Sign in to reconnect.',
}

export function accountText({ status, canSignIn }: Pick<State['account'], 'status' | 'canSignIn'>): string | null {
  if (!canSignIn && status === 'none') return 'No account selected.'
  if (!canSignIn && status === 'signedOut') return 'Signed out of the overlay.'
  return status === 'ready' ? null : ACCOUNT[status]
}
