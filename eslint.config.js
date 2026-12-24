import js from '@eslint/js'
import ts from 'typescript-eslint'

const NODE_GLOBALS = [
  'AbortSignal', 'URL', 'URLSearchParams', 'WebSocket', 'clearTimeout', 'console', 'crypto', 'fetch',
  'performance', 'process', 'setTimeout',
]

export default [
  js.configs.recommended,
  ...ts.configs.recommended,
  {
    files: ['experiments/performance/*.mjs'],
    languageOptions: { globals: Object.fromEntries(NODE_GLOBALS.map(name => [name, 'readonly'])) },
  },
]
