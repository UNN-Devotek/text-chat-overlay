import catalog from '../shared/commands.json'

export type RelayCommand = { name: string, usage: string, description: string, moderator: boolean }

/** The relay runs these. It refuses the ones of moderators to everyone else. */
export const relayCommands = (moderator: boolean): RelayCommand[] =>
  (catalog.relay as { name: string, arguments: string, description: string, moderator?: true }[])
    .filter(command => moderator || !command.moderator)
    .map(({ name, arguments: args, description, moderator: only = false }) =>
      ({ name, usage: `${name} ${args}`.trim(), description, moderator: only }))
