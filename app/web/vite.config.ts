import { createHash } from 'node:crypto'
import { readdirSync, readFileSync } from 'node:fs'
import { join, relative, sep } from 'node:path'
import { defineConfig, type Plugin } from 'vite'
import react from '@vitejs/plugin-react'

const apiTarget = process.env.API_PROXY_TARGET ?? 'http://localhost:8080'

/** Arquivos de `public/` que o app usa (sem os README). */
function publicFiles(dir = 'public'): string[] {
  return readdirSync(dir, { withFileTypes: true }).flatMap((e) => {
    const path = join(dir, e.name)
    if (e.isDirectory()) return publicFiles(path)
    return e.name.endsWith('.md') ? [] : ['/' + relative('public', path).split(sep).join('/')]
  })
}

/**
 * Publica `/sw.js` a partir de `sw.js`, com a lista do que fica guardado no aparelho e uma versão
 * tirada do conteúdo: um deploy que muda algo faz o navegador achar um service worker novo.
 * Das fontes, só o alfabeto latino vai junto; os outros entram no cache quando forem usados.
 */
function pwa(): Plugin {
  return {
    name: 'tennospath-sw',
    apply: 'build',
    generateBundle(_, bundle) {
      const built = Object.keys(bundle)
        .filter((f) => /\.(js|css)$/.test(f) || /-latin-[\w-]*\.woff2$/.test(f.replace('latin-ext', 'x')))
        .map((f) => '/' + f)
      const precache = ['/', ...built, ...publicFiles()].sort()
      const hash = createHash('sha256')
      for (const f of Object.values(bundle)) hash.update(f.fileName).update(f.type === 'chunk' ? f.code : f.source)
      for (const f of publicFiles()) hash.update(f).update(readFileSync('public' + f))
      const version = hash.digest('hex').slice(0, 12)
      const source = readFileSync('sw.js', 'utf8')
        .replace("const VERSION = '__VERSION__'", `const VERSION = ${JSON.stringify(version)}`)
        .replace('const PRECACHE = __PRECACHE__', `const PRECACHE = ${JSON.stringify(precache)}`)
      if (source.includes("'__VERSION__'") || source.includes('= __PRECACHE__'))
        this.error('sw.js: marcadores __VERSION__/__PRECACHE__ não encontrados')
      this.emitFile({ type: 'asset', fileName: 'sw.js', source })
    },
  }
}

export default defineConfig({
  plugins: [react(), pwa()],
  server: {
    port: 5173,
    strictPort: true,
    proxy: {
      '/api': { target: apiTarget, changeOrigin: true },
    },
  },
})
