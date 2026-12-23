import { createApp, type Component } from 'vue'
import { createPinia } from 'pinia'
import App from './App.vue'
import ConsoleApp from './ConsoleApp.vue'
import { consoleVmIdOf, windowLabel } from './platform'
import router, { syncSelection } from './router'
import './theme/fonts'
import './style.css'

// One bundle for every window: a VM's console window (label `console-<id>`) mounts the
// screen, the main window the shell (VM pages hold the settings).
const vmId = consoleVmIdOf(windowLabel())
const root: Component = vmId ? ConsoleApp : App
const app = createApp(root, vmId ? { vmId } : null).use(createPinia())
if (root === App) {
  syncSelection(router)
  app.use(router)
}
app.mount('#app')
