const formatters = {
  '12h': new Intl.DateTimeFormat(undefined, { hour: 'numeric', minute: '2-digit', hour12: true }),
  '24h': new Intl.DateTimeFormat(undefined, { hour: '2-digit', minute: '2-digit', hourCycle: 'h23' }),
}

/** Empty when the timestamp is not a valid date. */
export function timeText(timestamp: string, format: '12h' | '24h'): string {
  const date = new Date(Number(timestamp))
  return !timestamp || isNaN(date.getTime()) ? '' : formatters[format].format(date)
}
