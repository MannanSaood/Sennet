import { StrictMode } from 'react'
import { createRoot, hydrateRoot } from 'react-dom/client'
import { BrowserRouter } from 'react-router-dom'
import App from './App'
import '@fontsource-variable/overpass'
import '@fontsource-variable/overpass-mono'
import '@/index.css'
import '@/overhaul.css'
import '@/platform-demo.css'
import '@/site.css'
import 'highlight.js/styles/github-dark.css'

const root = document.getElementById('root')!
const app = <StrictMode><BrowserRouter><App /></BrowserRouter></StrictMode>

// Public pages arrive as HTML; the workspace and the dev server start empty.
if (root.hasChildNodes()) hydrateRoot(root, app)
else createRoot(root).render(app)
