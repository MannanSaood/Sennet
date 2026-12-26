import { defineConfig, type Plugin } from 'vite'
import react from '@vitejs/plugin-react'
import tailwindcss from '@tailwindcss/vite'
import path from 'path'
import { readFileSync } from 'fs'

const lab = path.resolve(__dirname, 'src/content/lab')

// {{lab:name}} in a docs page becomes src/content/lab/name.txt, which the failure lab wrote.
const labOutput: Plugin = {
  name: 'lab-output',
  enforce: 'pre',
  load(id) {
    if (!/\/content\/docs\/[^/]+\.md\?raw$/.test(id)) return
    const text = readFileSync(id.slice(0, -'?raw'.length), 'utf8').replace(/\r\n/g, '\n')
    return `export default ${JSON.stringify(text.replace(/\{\{lab:([\w.-]+)\}\}/g, (_, name) => readFileSync(path.join(lab, `${name}.txt`), 'utf8').replace(/\r\n/g, '\n').trimEnd()))}`
  },
}

// https://vite.dev/config/
export default defineConfig(({ isSsrBuild }) => ({
  server: { proxy: { '/api': 'http://127.0.0.1:8080', '/v1': 'http://127.0.0.1:8080', '/health': 'http://127.0.0.1:8080' } },
  plugins: [labOutput, react(), tailwindcss()],
  resolve: {
    alias: {
      "@": path.resolve(__dirname, "./src"),
    },
  },
  build: isSsrBuild ? { copyPublicDir: false } : { rollupOptions: { output: { manualChunks(id) {
    if (id.includes('recharts') || id.includes('d3-')) return 'charts';
    if (id.includes('firebase')) return 'firebase';
    if (id.includes('highlight.js')) return 'highlight';
    if (id.includes('react-markdown')) return 'markdown-react';
    if (/remark-|rehype-|unified|micromark|mdast|hast|unist/.test(id)) return 'markdown-core';
    if (id.includes('node_modules/react') || id.includes('react-router') || id.includes('@tanstack/react-query')) return 'react-core';
  } } } },
}))
