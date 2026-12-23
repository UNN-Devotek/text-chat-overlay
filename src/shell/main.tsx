import { createRoot } from 'react-dom/client'
import config from '../../src-tauri/tauri.conf.json'

const name = import.meta.env.VITE_PRODUCT_NAME ?? config.productName
const version = import.meta.env.VITE_VERSION ?? config.version
const root = document.getElementById('root')
if (root) createRoot(root).render(<main>{name} {version}</main>)
