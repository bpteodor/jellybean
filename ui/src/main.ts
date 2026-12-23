import { createApp, type Component } from 'vue'
import { createPinia } from 'pinia'
import App from './App.vue'
import ConsoleApp from './ConsoleApp.vue'
import SettingsApp from './SettingsApp.vue'
import { consoleVmIdOf, settingsVmIdOf, windowLabel } from './platform'
import router, { syncSelection } from './router'
import './theme/fonts'
import './style.css'

// One bundle for every window: a VM's settings window (label `settings-<id>`) mounts the
// settings editor, its console window (`console-<id>`) the screen, the main window the shell.
const label = windowLabel()
const settingsVmId = settingsVmIdOf(label)
const consoleVmId = consoleVmIdOf(label)
let root: Component = App
let vmId: string | null = null
if (consoleVmId) {
  root = ConsoleApp
  vmId = consoleVmId
} else if (settingsVmId) {
  root = SettingsApp
  vmId = settingsVmId
}
const app = createApp(root, vmId ? { vmId } : null).use(createPinia())
if (root === App) {
  syncSelection(router)
  app.use(router)
}
app.mount('#app')
