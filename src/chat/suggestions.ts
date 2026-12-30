import type { Projection } from '../ipc/store'
import type { Row } from '../ipc/types'
import catalog from '../shared/commands.json'
import { relayCommands } from './relayCommands'
import { recentSenders } from './text'

const NAME_LIMIT = 4

export type Choice = { value: string, detail: string }
export type Suggestion = { start: number, end: number, initial: number, choices: Choice[] }

/** The list opens upward, so that the most common commands come last. */
const COMMANDS: (Choice & { moderator?: boolean })[] = [
  ...Object.entries(catalog.events).map(([value, event]) => ({ value, detail: `Call ${event}` })),
  ...relayCommands(true).map(({ name, usage, description, moderator }) =>
    ({ value: name, detail: usage === name ? description : `${usage.slice(name.length + 1)} · ${description}`, moderator })).reverse(),
  ...catalog.commands.flatMap(({ names, description }) =>
    names.map(value => ({ value, detail: description }))).reverse(),
]

function commands(text: string, moderator: boolean): Suggestion | null {
  if (!/^\/\S*( \S*)?$/.test(text)) return null
  const typed = text.toLowerCase()
  const choices = COMMANDS.filter(command => command.value.startsWith(typed) && (moderator || !command.moderator))
  if (!choices.length) return null
  const exact = choices.findIndex(({ value }) => value === typed)
  return { start: 0, end: text.length, initial: exact < 0 ? choices.length - 1 : exact, choices }
}

function names(text: string, caret: number, rows: Row[]): Suggestion | null {
  const match = /(?:^|[\s,])@([^\s@,]{1,32})$/.exec(text.slice(0, caret))
  if (!match) return null
  const choices = recentSenders(rows, match[1], NAME_LIMIT).map(name => ({ value: `@${name}`, detail: '' }))
  return choices.length ? { start: caret - match[1].length - 1, end: caret, initial: 0, choices } : null
}

export const suggest = (text: string, caret: number, { rows, state }: Pick<Projection, 'rows' | 'state'>) =>
  names(text, caret, rows) ?? commands(text, state.session.moderator)

/** Clicking a name inserts a mention at the selection, apart from the word before it. */
export const mentionInsert = (text: string, start: number, name: string) =>
  `${start > 0 && !/\s/.test(text[start - 1]) ? ' ' : ''}@${name} `

export function replyText(text: string, name: string): string {
  const mention = `@${name} `
  return text.startsWith(mention) ? text : mention + text
}

export const warnFrom = (limit: number) => Math.ceil(limit * 200 / 255)
export const alarmFrom = (limit: number) => Math.ceil(limit * 241 / 255)
