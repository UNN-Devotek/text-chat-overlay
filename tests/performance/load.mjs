import { createHash, randomBytes } from 'node:crypto'
import { setTimeout as sleep } from 'node:timers/promises'

const address = process.env.TCO_MOCK_BIND ?? "127.0.0.1:18443"
if (!/^127\.0\.0\.1:\d{1,5}$/.test(address)) throw Error("Loopback mock required")
const [phase, target] = process.argv.slice(2)
const seconds = { game: 120, busy: 60, growth: 900 }[phase]
if (!Number.isInteger(seconds) || !['mock', 'discard', 'export'].includes(target)) {
  throw Error('Use game|busy|growth mock|discard|export')
}

const received = []

async function connect(index) {
  const verifier = randomBytes(32).toString('base64url')
  const query = new URLSearchParams({
    redirect_uri: 'http://127.0.0.1:18444/callback', state: 'performance',
    code_challenge_method: 'S256',
    code_challenge: createHash('sha256').update(verifier).digest('base64url'),
  })
  const name = 'Sender' + index
  const response = await fetch('https://' + address + '/signin?' + query, {
    method: 'POST', redirect: 'manual', signal: AbortSignal.timeout(5000),
    body: new URLSearchParams({ name, access_code: process.env.TCO_MOCK_ACCESS_CODE }),
  })
  if (response.status !== 303) throw Error('Mock sign-in failed ' + response.status)
  const code = new URL(response.headers.get('location')).searchParams.get('code')
  const socket = new WebSocket('wss://' + address + '/connect', { headers: { 'X-TextChat-Mod-Version': '1.0', 'User-Agent': 'TCO performance' } })
  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(Error('Mock timeout')), 5000)
    socket.onopen = () => socket.send(JSON.stringify({ type: 'signIn', code, code_verifier: verifier }))
    socket.onclose = () => reject(Error('Mock disconnected'))
    socket.onerror = () => reject(Error('Mock socket error'))
    socket.onmessage = event => {
      const frame = JSON.parse(event.data)
      if (index === 0 && frame.type === 'message') received.push(frame.message)
      if (frame.type === 'connected') {
        clearTimeout(timer)
        resolve(socket)
      }
    }
  })
}

const sockets = []
try {
  if (target === 'mock') {
    if (!process.env.TCO_MOCK_ACCESS_CODE) throw Error('Set TCO_MOCK_ACCESS_CODE')
    for (let index = 0; index < 20; index++) sockets.push(await connect(index))
  }
  let sequence = phase === 'busy' ? 120 : 0
  const expected = new Set()
  if (target !== 'export') console.log('READY', phase)
  const start = performance.now()
  for (let second = 0; second < seconds; second++) {
    const burst = phase === 'busy' && second === 30
    for (let i = burst ? 100 : 0; i >= 0; i--) {
      const offset = i ? second : second + 0.5
      if (target !== 'export' && (i === 100 || !i)) {
        await sleep(Math.max(0, start + offset * 1000 - performance.now()))
      }
      const sender = sequence++ % 20
      const message = ('TCO-' + String(sequence).padStart(6, '0')).padEnd(64, 'x')
      const body = JSON.stringify({ type: 'message', channel: 1, whisper_target: null, message })
      if (target === 'export') console.log(JSON.stringify({ second: offset, sender, message }))
      if (target === 'mock') {
        expected.add(message)
        const socket = sockets[sender]
        if (socket.readyState !== WebSocket.OPEN) throw Error('Sender disconnected')
        socket.send(body)
      }
    }
  }
  if (target !== 'export') await sleep(Math.max(0, start + seconds * 1000 - performance.now()))
  if (target === 'mock' && (received.length !== expected.size || received.some(text => !expected.delete(text)))) {
    throw Error('Missing, duplicate or unexpected mock messages')
  }
} finally {
  for (const socket of sockets) socket.close()
}
