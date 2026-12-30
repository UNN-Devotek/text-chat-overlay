import { execFileSync } from 'node:child_process'
import { fileURLToPath } from 'node:url'
import { createServer } from 'node:http'
import { createRequire } from 'node:module'
import { resolve } from 'node:path'
import { createInterface } from 'node:readline'
import { setTimeout as sleep } from 'node:timers/promises'

// Use the pinned overlay's existing ws installation.
const { WebSocketServer } = createRequire(resolve(process.argv[2], 'package.json'))('ws')
const parentId = '00000000-0000-0000-0000-000000000001'
const channelId = '00000000-0000-0000-0000-000000000005'
const color = '#ffffff'
const channels = [{ id: parentId, parentId: null, name: 'Fallout 76', color,
  children: [{ id: channelId, parentId, name: 'General', color }] }]
const user = { userId: '1', username: 'Observer', displayName: 'Observer', discordLinked: true }
const token = crypto.randomUUID()
const server = createServer((req, res) => {
  const path = req.url.split('?')[0]
  req.resume()
  let data = []
  if (path === '/api/users' && req.method === 'POST') data = { ...user, token }
  else if (path === '/api/channels') data = channels
  else if (path.startsWith('/api/auth/discord-status/')) data = { linked: true }
  else if (path === '/api/users/me') data = user
  else if (path === '/api/block') data = { blocked: [] }
  else if (path === '/api/guilds/me') data = { guild: null, invites: [], applications: [] }
  else if (path === '/api/guilds') data = { guilds: [] }
  else if (path === '/api/moderation/hud-auto-event-mute') data = { muted: false }
  else if (path === '/api/presence/same-server') {
    data = { serverEndpoint: null, users: [], totalChatMod: 0, allPlayers: null }
  }
  res.writeHead(200, { 'Content-Type': 'application/json' })
  res.end(JSON.stringify({ success: true, data }))
})
const relay = new WebSocketServer({ server, path: '/ws' })
relay.on('connection', (socket, req) => {
  if (req.headers['x-auth-token'] !== token) return socket.close(1008)
  console.log('Connected')
  socket.on('message', raw => {
    const { type, payload } = JSON.parse(raw)
    if (type === 'chat:history') {
      socket.send(JSON.stringify({ type, payload: { channelId: payload.channelId, messages: [] } }))
    }
  })
  socket.on('close', () => console.log('Disconnected'))
})
server.listen(18445, '127.0.0.1', () => console.log('Listening'))

const load = fileURLToPath(new URL('load.mjs', import.meta.url))
for await (const phase of createInterface({ input: process.stdin })) {
  const rows = execFileSync(process.execPath, [load, phase, 'export'], { encoding: 'utf8' })
    .trim().split('\n').map(line => JSON.parse(line))
  if (relay.clients.size !== 1) throw Error('Expected one connected overlay')
  const [socket] = relay.clients
  console.log('READY', rows.length)
  const start = performance.now()
  let previous
  for (const { second, sender, message } of rows) {
    if (second !== previous) await sleep(Math.max(0, start + second * 1000 - performance.now()))
    previous = second
    if (socket.readyState !== 1) throw Error('Overlay disconnected')
    socket.send(JSON.stringify({ type: 'chat:message', payload: {
      id: message.slice(0, 10), channelId, username: 'Sender' + sender,
      userId: String(sender + 2), content: message, createdAt: new Date().toISOString(),
    } }))
  }
  console.log('Sent')
}
